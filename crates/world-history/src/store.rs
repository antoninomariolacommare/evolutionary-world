use crate::{digest, engine_id, fail, integer, Result};
use fs2::FileExt;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use sim_core::history::RecordedEvent;
use sim_core::history::{Observation, VitalKind, MAX_BATCH_BYTES, MAX_BATCH_EVENTS, MAX_EVENT_BYTES};
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) const SCHEMA: i64 = 3;
pub const MAX_PAGE: usize = 1000;

/// One owner for the entire run, not merely one lock per SQLite transaction.
pub struct Store {
    pub(crate) conn: Connection,
    pub(crate) dir: PathBuf,
    pub(crate) world_id: String,
    pub(crate) timeline_id: String,
    pub(crate) engine: String,
    pub(crate) _writer_lock: File,
    #[cfg(test)]
    pub(crate) fault: Option<crate::tests::Fault>,
}

fn lock(dir: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("history.lock"))?;
    file.try_lock_exclusive()
        .map_err(|e| fail(format!("history already has a writer, or lock unavailable: {e}")))?;
    Ok(file)
}
fn configure(conn: &Connection) -> Result<()> {
    conn.busy_timeout(std::time::Duration::from_secs(2))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "cache_size", -8192)?;
    conn.pragma_update(None, "wal_autocheckpoint", 256)?;
    conn.pragma_update(None, "journal_size_limit", 8 * 1024 * 1024)?;
    Ok(())
}
pub(crate) fn schema(conn: &Connection) -> Result<()> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if !(1..=SCHEMA).contains(&version) {
        return Err(fail(format!(
            "unsupported history schema {version}; expected {SCHEMA}"
        )));
    }
    Ok(())
}
pub(crate) fn page_limit(limit: usize) -> Result<i64> {
    if !(1..=MAX_PAGE).contains(&limit) {
        return Err(fail("page limit must be 1..=1000"));
    }
    Ok(limit as i64)
}

impl Store {
    /// Version zero is either an empty DB or the server's legacy memories DB.
    /// Migration adds tables without rewriting or claiming completeness of old memories.
    pub fn create(dir: &Path, tick: u64, origin: &str) -> Result<Self> {
        fs::create_dir_all(dir)?;
        let writer = lock(dir)?;
        if dir.join("manifest.json").exists() {
            return Err(fail("archive already exists; use resume"));
        }
        let mut conn = Connection::open(dir.join("world.sqlite"))?;
        configure(&conn)?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version != 0 {
            return Err(fail("archive is not empty; refusing to replace history"));
        }
        let other: i64 = conn.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT IN ('memories','sqlite_sequence')", [], |r| r.get(0))?;
        if other != 0 {
            return Err(fail("unrecognized version-zero database"));
        }
        let nonce = format!(
            "{}:{}:{}",
            dir.display(),
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        );
        let world_id = digest(nonce.as_bytes());
        let timeline_id = digest(format!("{world_id}:initial").as_bytes());
        let tx = conn.transaction()?;
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.execute_batch(include_str!("lifecycle.sql"))?;
        tx.execute_batch(include_str!("social.sql"))?;
        tx.execute(
            "INSERT INTO archive_meta VALUES (1, ?, ?, ?, ?, ?)",
            params![world_id, timeline_id, engine_id(), integer(tick)?, origin],
        )?;
        tx.commit()?;
        Ok(Self {
            conn,
            dir: dir.into(),
            world_id,
            timeline_id,
            engine: engine_id(),
            _writer_lock: writer,
            #[cfg(test)]
            fault: None,
        })
    }

    pub fn open(dir: &Path) -> Result<Self> {
        let store = Self::open_archive(dir)?;
        store.ensure_not_concluded()?;
        if store.engine != engine_id() {
            return Err(fail(
                "archive engine/build/environment differs; exact recovery refused; use the original engine",
            ));
        }
        configure(&store.conn)?;
        Ok(store)
    }

    // Preservation may inspect an old engine's published files, but never executes it.
    pub(crate) fn open_archive(dir: &Path) -> Result<Self> {
        let writer = lock(dir)?;
        let conn = Connection::open_with_flags(dir.join("world.sqlite"), OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        schema(&conn)?;
        let (world_id, timeline_id, engine): (String, String, String) = conn.query_row(
            "SELECT world_id,timeline_id,engine_id FROM archive_meta WHERE singleton=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let integrity: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if integrity != "ok" {
            return Err(fail(format!("SQLite integrity check: {integrity}")));
        }
        let (count, max): (i64, Option<i64>) =
            conn.query_row("SELECT count(*),max(seq) FROM batches", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
        if count == 0 || max != Some(count - 1) {
            return Err(fail("archive has missing batches"));
        }
        Ok(Self {
            conn,
            dir: dir.into(),
            world_id,
            timeline_id,
            engine,
            _writer_lock: writer,
            #[cfg(test)]
            fault: None,
        })
    }

    pub(crate) fn batch(&self, seq: u64) -> Result<Option<(u64, String, usize)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT tick,digest,event_count FROM batches WHERE seq=?",
                [integer(seq)?],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)? as u64,
                        r.get(1)?,
                        r.get::<_, i64>(2)? as usize,
                    ))
                },
            )
            .optional()?)
    }
    pub(crate) fn head(&self) -> Result<(u64, u64)> {
        Ok(self.conn.query_row(
            "SELECT seq,tick FROM batches ORDER BY seq DESC LIMIT 1",
            [],
            |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
        )?)
    }

    /// An identical retry is a no-op; even a zero-event tick is a durable batch.
    pub fn append(&mut self, seq: u64, tick: u64, events: &[Observation]) -> Result<()> {
        if events.len() > MAX_BATCH_EVENTS {
            return Err(fail("event batch too large"));
        }
        let events: Vec<_> = events.iter().cloned().map(RecordedEvent::Vital).collect();
        self.append_recorded(seq, tick, &events)
    }
    pub fn append_recorded(&mut self, seq: u64, tick: u64, events: &[RecordedEvent]) -> Result<()> {
        self.ensure_not_concluded()?;
        let social = crate::social::supported(&self.conn)?;
        if events.len() > MAX_BATCH_EVENTS {
            return Err(fail("event batch too large"));
        }
        let mut payloads = Vec::with_capacity(events.len());
        let mut bytes = 0usize;
        for event in events {
            if event.tick() != tick {
                return Err(fail("invalid observation tick"));
            }
            match event {
                RecordedEvent::Vital(e) if e.payload_version != 1 || e.individual.id.is_empty() => {
                    return Err(fail("invalid vital observation"))
                }
                RecordedEvent::Social(e) => {
                    if !social {
                        return Err(fail("social schema required"));
                    }
                    crate::social::validate(e)?;
                }
                _ => {}
            }
            let payload = serde_json::to_string(event)?;
            if payload.len() > MAX_EVENT_BYTES {
                return Err(fail("event exceeds size limit"));
            }
            bytes = bytes.saturating_add(payload.len());
            if bytes > MAX_BATCH_BYTES {
                return Err(fail("event byte capacity exceeded"));
            }
            payloads.push(payload);
        }
        let previous = if seq == 0 {
            "origin".to_owned()
        } else {
            let (previous_tick, hash, _) = self
                .batch(seq - 1)?
                .ok_or_else(|| fail("missing previous batch"))?;
            if previous_tick.checked_add(1) != Some(tick) {
                return Err(fail("autonomous history requires consecutive ticks"));
            }
            hash
        };
        let hash = digest(&serde_json::to_vec(&(previous, seq, tick, &payloads))?);
        if let Some((old_tick, old_hash, count)) = self.batch(seq)? {
            if old_tick != tick || old_hash != hash || count != events.len() {
                return Err(fail(format!("history divergence at operation {seq}")));
            }
            let mut stmt = self
                .conn
                .prepare(if social {"SELECT payload FROM (SELECT ordinal,payload FROM events WHERE seq=?1 UNION ALL SELECT ordinal,payload FROM social_events WHERE seq=?1) ORDER BY ordinal"} else {"SELECT payload FROM events WHERE seq=? ORDER BY ordinal"})?;
            let old = stmt
                .query_map([integer(seq)?], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            if old != payloads {
                return Err(fail(format!(
                    "history event content divergence at operation {seq}"
                )));
            }
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO batches VALUES (?,?,?,?)",
            params![integer(seq)?, integer(tick)?, hash, events.len() as i64],
        )?;
        for (ordinal, (event, payload)) in events.iter().zip(&payloads).enumerate() {
            let e = match event {
                RecordedEvent::Vital(e) => e,
                RecordedEvent::Social(e) => {
                    tx.execute(
                        "INSERT INTO social_events VALUES (?,?,?,?,?,?,?)",
                        params![
                            integer(seq)?,
                            ordinal as i64,
                            integer(tick)?,
                            e.kind,
                            e.payload_version,
                            e.source,
                            payload
                        ],
                    )?;
                    crate::social::project(&tx, seq, ordinal, e)?;
                    continue;
                }
            };
            if e.kind == VitalKind::IndividualObserved {
                let exists: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM individuals WHERE id=?)",
                    [&e.individual.id],
                    |r| r.get(0),
                )?;
                if exists {
                    return Err(fail("individual ID reused; refusing to merge distinct lives"));
                }
            }

            let kind = serde_json::to_value(&e.kind)?.as_str().unwrap().to_owned();
            tx.execute(
                "INSERT INTO events VALUES (?,?,?,?,?,?,?,?)",
                params![
                    integer(seq)?,
                    ordinal as i64,
                    integer(tick)?,
                    kind,
                    e.individual.id,
                    e.payload_version,
                    e.source,
                    payload
                ],
            )?;
            tx.execute(
                "INSERT INTO individuals VALUES (?,?,?) ON CONFLICT(id) DO NOTHING",
                params![e.individual.id, integer(seq)?, payload],
            )?;
            for (role, parent) in [
                ("mother", &e.individual.mother_id),
                ("father", &e.individual.father_id),
            ] {
                if let Some(parent) = parent {
                    let old: Option<String> = tx
                        .query_row(
                            "SELECT parent_id FROM parentage WHERE child_id=? AND role=?",
                            params![e.individual.id, role],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if old.as_ref().is_some_and(|v| v != parent) {
                        return Err(fail("parentage divergence"));
                    }
                    tx.execute(
                        "INSERT INTO parentage VALUES (?,?,?) ON CONFLICT(child_id,role) DO NOTHING",
                        params![e.individual.id, role, parent],
                    )?;
                }
            }
        }
        #[cfg(test)]
        if self.fault == Some(crate::tests::Fault::BeforeBatchCommit) {
            return Err(fail("simulated interruption before batch commit"));
        }
        tx.commit()?;
        #[cfg(test)]
        self.trip(crate::tests::Fault::AfterBatchCommit)?;
        Ok(())
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct EventRow {
    pub sequence: u64,
    pub ordinal: u64,
    pub observation: Observation,
}

/// Read-only, bounded queries. No live organism is required.
pub struct Reader {
    pub(crate) conn: Connection,
}
impl Reader {
    pub fn open(dir: &Path) -> Result<Self> {
        let conn = Connection::open_with_flags(dir.join("world.sqlite"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        schema(&conn)?;
        conn.pragma_update(None, "cache_size", -2048)?;
        Ok(Self { conn })
    }
    pub fn identity(&self) -> Result<(String, String)> {
        Ok(self.conn.query_row(
            "SELECT world_id,timeline_id FROM archive_meta WHERE singleton=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }
    pub fn individuals(&self, after: &str, limit: usize) -> Result<Vec<Observation>> {
        let mut s = self
            .conn
            .prepare("SELECT initial_payload FROM individuals WHERE id>? ORDER BY id LIMIT ?")?;
        let rows = s.query_map(params![after, page_limit(limit)?], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        let mut bytes = 0usize;
        for row in rows {
            let payload = row?;
            if payload.len() > MAX_EVENT_BYTES {
                return Err(fail("oversized archived payload"));
            }
            bytes += payload.len();
            if bytes > MAX_BATCH_BYTES {
                break;
            }
            out.push(serde_json::from_str(&payload)?);
        }
        Ok(out)
    }
    pub fn individual(&self, id: &str) -> Result<Option<Observation>> {
        let row: Option<String> = self
            .conn
            .query_row("SELECT initial_payload FROM individuals WHERE id=?", [id], |r| {
                r.get(0)
            })
            .optional()?;
        row.map(|s| serde_json::from_str(&s).map_err(Into::into))
            .transpose()
    }
    pub fn events(
        &self,
        subject: Option<&str>,
        after: Option<(u64, u64)>,
        limit: usize,
    ) -> Result<Vec<EventRow>> {
        let (seq, ordinal) = match after {
            Some((s, o)) => (integer(s)?, integer(o)?),
            None => (-1, -1),
        };
        // Separate statements preserve the subject index on biographies.
        let sql = if subject.is_some() {
            "SELECT seq,ordinal,payload FROM events WHERE subject_id=?1 AND (seq,ordinal)>(?2,?3) ORDER BY seq,ordinal LIMIT ?4"
        } else {
            "SELECT seq,ordinal,payload FROM events WHERE ?1 IS NULL AND (seq,ordinal)>(?2,?3) ORDER BY seq,ordinal LIMIT ?4"
        };
        let mut s = self.conn.prepare(sql)?;
        let rows = s.query_map(params![subject, seq, ordinal, page_limit(limit)?], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?))
        })?;
        let mut out = Vec::new();
        let mut bytes = 0usize;
        for row in rows {
            let (s, o, p) = row?;
            if p.len() > MAX_EVENT_BYTES {
                return Err(fail("oversized archived payload"));
            }
            bytes += p.len();
            if bytes > MAX_BATCH_BYTES {
                break;
            }
            out.push(EventRow {
                sequence: s as u64,
                ordinal: o as u64,
                observation: serde_json::from_str(&p)?,
            });
        }
        Ok(out)
    }

    pub fn parents(&self, id: &str) -> Result<Vec<(String, String)>> {
        let mut s = self
            .conn
            .prepare("SELECT role,parent_id FROM parentage WHERE child_id=? ORDER BY role")?;
        let rows = s
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }
    pub fn children(&self, id: &str, after: &str, limit: usize) -> Result<Vec<String>> {
        let mut s=self.conn.prepare("SELECT DISTINCT child_id FROM parentage WHERE parent_id=? AND child_id>? ORDER BY child_id LIMIT ?")?;
        let rows = s
            .query_map(params![id, after, page_limit(limit)?], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }
}
