//! Archive lifecycle is observer metadata, never simulation state.
use crate::{digest, engine_id, fail, integer, Checkpoint, Reader, Result, Session, Store};
use fs2::FileExt;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs::File, io::BufReader, path::Path};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WorldState {
    Active,
    Suspended,
    Concluded,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InitialMetadata {
    pub seed: Option<u64>,
    /// Configuration available at observation start; not a claim about an imported world's past.
    pub configuration: Option<Value>,
    pub recorded_at_tick: Option<u64>,
    pub engine_version: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Conclusion {
    pub version: u32,
    pub reason: String,
    pub checkpoint: Checkpoint,
    pub seed: u64,
    pub final_configuration: Value,
    pub statistics: Value,
}
#[derive(Debug, Serialize)]
pub struct WorldStatus {
    pub state: WorldState,
    pub archive_schema: i64,
    pub world_id: String,
    pub timeline_id: String,
    pub engine_id: String,
    pub engine_matches: bool,
    pub start_tick: u64,
    pub durable_tick: u64,
    pub durable_sequence: u64,
    pub origin: String,
    pub initial: InitialMetadata,
    pub conclusion: Option<Conclusion>,
}
fn lifecycle(conn: &Connection) -> Result<(InitialMetadata, Option<Conclusion>)> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version == 1 {
        return Ok((InitialMetadata::default(), None));
    }
    let (initial, final_record): (String, Option<String>) = conn.query_row(
        "SELECT initial_json,conclusion_json FROM lifecycle WHERE singleton=1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok((
        serde_json::from_str(&initial)?,
        final_record.map(|v| serde_json::from_str(&v)).transpose()?,
    ))
}

/// Read metadata without constructing a Simulation or requiring the original engine.
/// A shared lease stabilizes SUSPENDED; an exclusive writer lease means ACTIVE.
/// Kernel lock release after a crash can never manufacture CONCLUDED.
pub fn status(dir: &Path) -> Result<WorldStatus> {
    let lock = File::open(dir.join("history.lock"))?;
    let active = match FileExt::try_lock_shared(&lock) {
        Ok(()) => false,
        Err(e) if e.raw_os_error() == fs2::lock_contended_error().raw_os_error() => true,
        Err(e) => return Err(e.into()),
    };
    let reader = Reader::open(dir)?;
    let tx = reader.conn.unchecked_transaction()?;
    let archive_schema = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let (world_id, timeline_id, engine, start, origin): (String, String, String, i64, String) = tx
        .query_row(
            "SELECT world_id,timeline_id,engine_id,start_tick,origin FROM archive_meta WHERE singleton=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
    let (sequence, tick): (i64, i64) = tx.query_row(
        "SELECT seq,tick FROM batches ORDER BY seq DESC LIMIT 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let (initial, conclusion) = lifecycle(&tx)?;
    Ok(WorldStatus {
        state: if conclusion.is_some() {
            WorldState::Concluded
        } else if active {
            WorldState::Active
        } else {
            WorldState::Suspended
        },
        archive_schema,
        world_id,
        timeline_id,
        engine_matches: engine == engine_id(),
        engine_id: engine,
        start_tick: start.try_into()?,
        durable_tick: tick.try_into()?,
        durable_sequence: sequence.try_into()?,
        origin,
        initial,
        conclusion,
    })
}

impl Store {
    pub(crate) fn ensure_not_concluded(&self) -> Result<()> {
        let version: i64 = self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        let concluded = version >= 2
            && self.conn.query_row(
                "SELECT conclusion_json IS NOT NULL FROM lifecycle WHERE singleton=1",
                [],
                |r| r.get::<_, bool>(0),
            )?;
        if concluded {
            return Err(fail(
                "world is permanently CONCLUDED; historical queries remain available",
            ));
        }
        Ok(())
    }
    pub(crate) fn record_initial(&self, sim: &sim_core::sim::simulation::Simulation) -> Result<()> {
        let metadata = InitialMetadata {
            seed: Some(sim.world_seed),
            configuration: Some(json!({"population_limit": sim.population_limit(), "physics": sim.physics})),
            recorded_at_tick: Some(sim.tick_count),
            engine_version: Some(env!("HISTORY_ENGINE_VERSION").into()),
        };
        self.conn.execute(
            "UPDATE lifecycle SET initial_json=? WHERE singleton=1",
            [serde_json::to_string(&metadata)?],
        )?;
        Ok(())
    }
    /// Stream one bounded batch at a time; verify every confirmed event, including
    /// history older than the final checkpoint, without materializing the archive.
    fn verify_history(&self) -> Result<()> {
        let bad_fk: bool = self
            .conn
            .prepare("PRAGMA foreign_key_check")?
            .query([])?
            .next()?
            .is_some();
        if bad_fk {
            return Err(fail("archive foreign key inconsistency"));
        }
        let start: i64 =
            self.conn
                .query_row("SELECT start_tick FROM archive_meta WHERE singleton=1", [], |r| {
                    r.get(0)
                })?;
        let mut batches = self
            .conn
            .prepare("SELECT seq,tick,digest,event_count FROM batches ORDER BY seq")?;
        let mut rows = batches.query([])?;
        let mut previous = "origin".to_owned();
        let mut expected = 0u64;
        let social = crate::social::supported(&self.conn)?;
        let mut events = self.conn.prepare(if social {
            "SELECT ordinal,tick,kind,subject_id,payload_version,source,payload,'vital' AS domain FROM events WHERE seq=?1 UNION ALL SELECT ordinal,tick,kind,'',payload_version,source,payload,'social' FROM social_events WHERE seq=?1 ORDER BY ordinal"
        } else {"SELECT ordinal,tick,kind,subject_id,payload_version,source,payload,'vital' AS domain FROM events WHERE seq=? ORDER BY ordinal"})?;
        while let Some(row) = rows.next()? {
            let seq: i64 = row.get(0)?;
            let tick: i64 = row.get(1)?;
            let hash: String = row.get(2)?;
            let count: i64 = row.get(3)?;
            if seq != integer(expected)?
                || start.checked_add(seq) != Some(tick)
                || !(0..=sim_core::history::MAX_BATCH_EVENTS as i64).contains(&count)
            {
                return Err(fail("invalid archive batch sequence/tick/count"));
            }
            let mut erows = events.query([seq])?;
            let mut payloads = Vec::new();
            let mut bytes = 0usize;
            while let Some(e) = erows.next()? {
                let payload: String = e.get(6)?;
                bytes = bytes.saturating_add(payload.len());
                if payload.len() > sim_core::history::MAX_EVENT_BYTES
                    || bytes > sim_core::history::MAX_BATCH_BYTES
                    || payloads.len() >= sim_core::history::MAX_BATCH_EVENTS
                {
                    return Err(fail("oversized history batch"));
                }
                let observation: sim_core::history::RecordedEvent = serde_json::from_str(&payload)?;
                let (kind, subject, version, source, domain) = match &observation {
                    sim_core::history::RecordedEvent::Vital(v) => (
                        serde_json::to_value(&v.kind)?.as_str().unwrap().to_owned(),
                        v.individual.id.clone(),
                        v.payload_version,
                        v.source.as_str(),
                        "vital",
                    ),
                    sim_core::history::RecordedEvent::Social(v) => {
                        crate::social::validate(v)?;
                        crate::social::verify_event_projection(&self.conn, seq, e.get(0)?, v)?;
                        (
                            v.kind.clone(),
                            String::new(),
                            v.payload_version,
                            v.source.as_str(),
                            "social",
                        )
                    }
                };
                if e.get::<_, i64>(0)? != payloads.len() as i64
                    || e.get::<_, i64>(1)? != tick
                    || observation.tick() != tick as u64
                    || version != 1
                    || e.get::<_, i64>(4)? != 1
                    || e.get::<_, String>(3)? != subject
                    || e.get::<_, String>(5)? != source
                    || e.get::<_, String>(2)? != kind
                    || e.get::<_, String>(7)? != domain
                {
                    return Err(fail("historical event projection mismatch"));
                }
                payloads.push(payload);
            }
            if payloads.len() as i64 != count
                || digest(&serde_json::to_vec(&(
                    &previous,
                    expected,
                    tick as u64,
                    &payloads,
                ))?) != hash
            {
                return Err(fail("historical batch content/hash mismatch"));
            }
            previous = hash;
            expected += 1;
        }
        if expected == 0 {
            return Err(fail("empty archive"));
        }
        // The query projections must still describe the immutable source events.
        let projections_bad: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM individuals i WHERE i.initial_payload IS NOT
                 (SELECT e.payload FROM events e WHERE e.subject_id=i.id ORDER BY seq,ordinal LIMIT 1)
                 OR i.first_seq IS NOT (SELECT min(seq) FROM events e WHERE e.subject_id=i.id))
             OR EXISTS(SELECT 1 FROM events e WHERE NOT EXISTS(SELECT 1 FROM individuals i WHERE i.id=e.subject_id))
             OR EXISTS(SELECT 1 FROM parentage p WHERE p.role NOT IN ('mother','father') OR NOT EXISTS(
                 SELECT 1 FROM events e WHERE e.subject_id=p.child_id AND
                 json_extract(e.payload, '$.individual.' || p.role || '_id')=p.parent_id))
             OR EXISTS(SELECT 1 FROM events e JOIN (SELECT 'mother' AS role UNION ALL SELECT 'father') roles
                 WHERE json_extract(e.payload, '$.individual.' || roles.role || '_id') IS NOT NULL
                 AND NOT EXISTS(SELECT 1 FROM parentage p WHERE p.child_id=e.subject_id AND p.role=roles.role
                 AND p.parent_id=json_extract(e.payload, '$.individual.' || roles.role || '_id')))",
            [], |r| r.get(0),
        )?;
        if projections_bad {
            return Err(fail("historical identity/genealogy projection mismatch"));
        }
        crate::social::verify_projection(&self.conn)?;
        Ok(())
    }
}

// Deserialize only the existing summary/configuration fields. Ignored checkpoint
// fields are skipped by serde; no simulation is instantiated or advanced here.
#[derive(Deserialize)]
struct Facts {
    version: u32,
    tick_count: u64,
    world_seed: u64,
    current_era: String,
    history: Value,
    organisms: Vec<LifeStatus>,
    runtime: Configuration,
}
#[derive(Deserialize)]
struct LifeStatus {
    alive: bool,
}
#[derive(Deserialize, Serialize)]
struct Configuration {
    population_limit: usize,
    physics: Value,
}

fn seal(mut store: Store, reason: &str) -> Result<Conclusion> {
    store.ensure_not_concluded()?;
    store.verify_history()?;
    let checkpoint = store.published_checkpoint()?;
    if store.head()? != (checkpoint.sequence, checkpoint.tick) {
        return Err(fail(
            "durable history is ahead of checkpoint; original engine recovery required",
        ));
    }
    let facts: Facts = serde_json::from_reader(BufReader::new(File::open(
        store.dir.join("checkpoints").join(&checkpoint.file),
    )?))?;
    if facts.version != 8 || facts.tick_count != checkpoint.tick {
        return Err(fail("unsupported or mismatched final checkpoint"));
    }
    let initial = lifecycle(&store.conn)?.0;
    if initial.seed.is_some_and(|seed| seed != facts.world_seed) {
        return Err(fail("initial and final seed mismatch"));
    }
    let conclusion = Conclusion {
        version: 1,
        reason: reason.to_owned(),
        checkpoint,
        seed: facts.world_seed,
        final_configuration: serde_json::to_value(facts.runtime)?,
        statistics: json!({"population": facts.organisms.iter().filter(|o| o.alive).count(), "current_era": facts.current_era, "history": facts.history}),
    };
    // The final checkpoint is already durable. Schema upgrade and the permanent
    // marker commit together; pre-commit failures leave the prior world resumable.
    store.conn.pragma_update(None, "synchronous", "FULL")?;
    let tx = store.conn.transaction()?;
    if tx.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? == 1 {
        tx.execute_batch(include_str!("lifecycle.sql"))?;
    }
    tx.execute(
        "UPDATE lifecycle SET conclusion_json=? WHERE singleton=1 AND conclusion_json IS NULL",
        params![serde_json::to_string(&conclusion)?],
    )?;
    #[cfg(test)]
    if store.fault == Some(crate::tests::Fault::BeforeConclusion) {
        return Err(fail("interrupted before conclusion commit"));
    }
    tx.commit()?;
    #[cfg(test)]
    store.trip(crate::tests::Fault::AfterConclusion)?;
    Ok(conclusion)
}

/// Permanently preserve a world. No tick is invented and no death is emitted.
/// A compatible engine may recover its durable tail; an incompatible engine may
/// only seal an already coordinated pair, without loading a Simulation.
pub fn conclude(dir: &Path, reason: &str) -> Result<Conclusion> {
    if reason.trim().is_empty() || reason.len() > 4096 {
        return Err(fail(
            "conclusion reason must contain 1..=4096 bytes of nonblank text",
        ));
    }
    conclude_store(Store::open_archive(dir)?, reason)
}
fn conclude_store(store: Store, reason: &str) -> Result<Conclusion> {
    if let Some(existing) = lifecycle(&store.conn)?.1 {
        if existing.reason == reason {
            return Ok(existing);
        }
        return Err(fail(
            "world is already permanently concluded with a different reason",
        ));
    }
    let checkpoint = store.published_checkpoint()?;
    if store.head()? != (checkpoint.sequence, checkpoint.tick) {
        if store.engine != engine_id() {
            return Err(fail("incompatible engine: use the original executable to recover the durable tail and publish its checkpoint before conclusion"));
        }
        let mut session = Session::resume_store(store)?;
        session.checkpoint()?;
        seal(session.into_store(), reason)
    } else {
        seal(store, reason)
    }
}

#[cfg(test)]
mod tests;
