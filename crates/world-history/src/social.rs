//! Rebuildable social projections and bounded observer-only queries.
use crate::{fail, integer, Reader, Result};
use rusqlite::{params, Connection, Transaction};
use serde::{Deserialize, Serialize};
use sim_core::history::social::{RecordedEvent, SocialObservation};
use sim_core::history::{MAX_BATCH_BYTES, MAX_EVENT_BYTES};
use std::collections::BTreeSet;

pub(crate) fn supported(conn: &Connection) -> Result<bool> {
    Ok(conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? >= 3)
}
pub(crate) fn validate(e: &SocialObservation) -> Result<()> {
    if e.protocol != "social"
        || e.payload_version != 1
        || e.kind.is_empty()
        || e.kind.len() > 128
        || e.source.is_empty()
        || e.source.len() > 256
        || e.individuals.len() + e.communities.len() > 4096
    {
        return Err(fail("unsupported or invalid social event protocol"));
    }
    let mut keys = BTreeSet::new();
    for (scope, parties) in [("individual", &e.individuals), ("community", &e.communities)] {
        for p in parties {
            if p.id.is_empty()
                || p.id.len() > 4096
                || p.role.is_empty()
                || p.role.len() > 128
                || !keys.insert((scope, &p.id, &p.role))
            {
                return Err(fail("invalid/duplicate social participant"));
            }
        }
    }
    Ok(())
}
pub(crate) fn project(tx: &Transaction, seq: u64, ordinal: usize, e: &SocialObservation) -> Result<()> {
    for (scope, parties) in [("individual", &e.individuals), ("community", &e.communities)] {
        for p in parties {
            tx.execute(
                "INSERT INTO social_parties VALUES (?,?,?,?,?)",
                params![integer(seq)?, ordinal as i64, scope, p.id, p.role],
            )?;
            if scope == "community" {
                tx.execute(
                    "INSERT INTO communities VALUES (?,?,?) ON CONFLICT(id) DO NOTHING",
                    params![p.id, integer(seq)?, ordinal as i64],
                )?;
            }
        }
    }
    Ok(())
}
pub(crate) fn verify_event_projection(
    conn: &Connection,
    seq: i64,
    ordinal: i64,
    e: &SocialObservation,
) -> Result<()> {
    let mut expected = BTreeSet::new();
    for (scope, parties) in [("individual", &e.individuals), ("community", &e.communities)] {
        for p in parties {
            expected.insert((scope.to_owned(), p.id.clone(), p.role.clone()));
        }
    }
    let mut stmt =
        conn.prepare("SELECT scope,id,role FROM social_parties WHERE seq=? AND ordinal=? LIMIT 4097")?;
    let actual = stmt
        .query_map(params![seq, ordinal], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<BTreeSet<_>>>()?;
    if actual != expected {
        return Err(fail("social projection mismatch"));
    }
    Ok(())
}
pub(crate) fn verify_projection(conn: &Connection) -> Result<()> {
    if !supported(conn)? {
        return Ok(());
    }
    let bad:bool=conn.query_row("SELECT EXISTS(SELECT 1 FROM communities c WHERE (c.first_seq,c.first_ordinal) IS NOT
        (SELECT p.seq,p.ordinal FROM social_parties p WHERE p.scope='community' AND p.id=c.id ORDER BY p.seq,p.ordinal LIMIT 1))
      OR EXISTS(SELECT 1 FROM social_parties p WHERE p.scope='community' AND NOT EXISTS(SELECT 1 FROM communities c WHERE c.id=p.id))",[],|r|r.get(0))?;
    if bad {
        return Err(fail("community projection mismatch"));
    }
    Ok(())
}
impl crate::Store {
    /// Rebuild only derived indexes, under the existing writer lease. Source rows never change.
    pub fn rebuild_social_projections(&mut self) -> Result<()> {
        self.ensure_not_concluded()?;
        if !supported(&self.conn)? {
            return Err(fail("archive has no social protocol"));
        }
        let tx = self.conn.transaction()?;
        tx.execute_batch("DELETE FROM communities; DELETE FROM social_parties;")?;
        {
            let mut s = tx.prepare("SELECT seq,ordinal,payload FROM social_events ORDER BY seq,ordinal")?;
            let mut rows = s.query([])?;
            while let Some(r) = rows.next()? {
                let p: String = r.get(2)?;
                if p.len() > MAX_EVENT_BYTES {
                    return Err(fail("oversized social payload"));
                }
                let e: SocialObservation = serde_json::from_str(&p)?;
                validate(&e)?;
                project(&tx, r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as usize, &e)?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct SocialRow {
    pub sequence: u64,
    pub ordinal: u64,
    pub observation: SocialObservation,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct CommunityRow {
    pub id: String,
    pub first_sequence: u64,
    pub first_ordinal: u64,
}
#[derive(Default)]
pub struct SocialFilter<'a> {
    pub individual: Option<&'a str>,
    pub other_individual: Option<&'a str>,
    pub community: Option<&'a str>,
    pub other_community: Option<&'a str>,
    pub memberships: bool,
    pub conflicts: bool,
}
impl Reader {
    pub fn social_available(&self) -> Result<bool> {
        supported(&self.conn)
    }
    pub fn communities(&self, after: &str, limit: usize) -> Result<Vec<CommunityRow>> {
        let limit = crate::store::page_limit(limit)?;
        if !self.social_available()? {
            return Ok(vec![]);
        }
        let mut s = self
            .conn
            .prepare("SELECT id,first_seq,first_ordinal FROM communities WHERE id>? ORDER BY id LIMIT ?")?;
        let r = s
            .query_map(params![after, limit], |r| {
                Ok(CommunityRow {
                    id: r.get(0)?,
                    first_sequence: r.get::<_, i64>(1)? as u64,
                    first_ordinal: r.get::<_, i64>(2)? as u64,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(r)
    }
    pub fn social(
        &self,
        filter: SocialFilter<'_>,
        after: Option<(u64, u64)>,
        limit: usize,
    ) -> Result<Vec<SocialRow>> {
        let limit = crate::store::page_limit(limit)?;
        if !self.social_available()? {
            return Ok(vec![]);
        }
        let (seq, ordinal) = match after {
            Some((s, o)) => (integer(s)?, integer(o)?),
            None => (-1, -1),
        };
        let subjects: Vec<_> = [
            ("individual", filter.individual),
            ("individual", filter.other_individual),
            ("community", filter.community),
            ("community", filter.other_community),
        ]
        .into_iter()
        .filter_map(|(scope, id)| id.map(|id| (scope, id)))
        .collect();
        let mut values = vec![
            rusqlite::types::Value::Integer(seq),
            rusqlite::types::Value::Integer(ordinal),
        ];
        let mut sql = if let Some((scope, id)) = subjects.first() {
            values.push((*id).to_owned().into());
            format!("SELECT s.seq,s.ordinal,s.payload FROM social_parties anchor INDEXED BY social_party_history JOIN social_events s ON s.seq=anchor.seq AND s.ordinal=anchor.ordinal WHERE anchor.scope='{scope}' AND anchor.id=?3 AND (anchor.seq,anchor.ordinal)>(?1,?2)")
        } else {
            String::from(
                "SELECT s.seq,s.ordinal,s.payload FROM social_events s WHERE (s.seq,s.ordinal)>(?1,?2)",
            )
        };
        for (scope, id) in subjects.iter().skip(1) {
            values.push((*id).to_owned().into());
            sql.push_str(&format!(" AND EXISTS(SELECT 1 FROM social_parties p WHERE p.seq=s.seq AND p.ordinal=s.ordinal AND p.scope='{scope}' AND p.id=?{})",values.len()));
        }
        if filter.memberships {
            sql.push_str(" AND s.kind IN ('MembershipObserved','MembershipChanged','MembershipInactive')");
        }
        if filter.conflicts {
            sql.push_str(" AND s.kind IN ('BattleObserved','BattleStarted','BattleEnded','HostilitiesDeclared','TreatyObserved','TreatyEstablished','TreatyRenewed','TreatyExpired','TreatyBroken')");
        }
        values.push(limit.into());
        if subjects.is_empty() {
            sql.push_str(&format!(" ORDER BY s.seq,s.ordinal LIMIT ?{}", values.len()));
        } else {
            sql.push_str(&format!(
                " GROUP BY anchor.seq,anchor.ordinal ORDER BY anchor.seq,anchor.ordinal LIMIT ?{}",
                values.len()
            ));
        }
        let mut statement = self.conn.prepare(&sql)?;
        let mut rows = statement.query(rusqlite::params_from_iter(values))?;
        let mut out = Vec::new();
        let mut bytes = 0usize;
        while let Some(r) = rows.next()? {
            let payload: String = r.get(2)?;
            if payload.len() > MAX_EVENT_BYTES {
                return Err(fail("oversized social payload"));
            }
            bytes += payload.len();
            if bytes > MAX_BATCH_BYTES {
                break;
            }
            let observation: SocialObservation = serde_json::from_str(&payload)?;
            validate(&observation)?;
            out.push(SocialRow {
                sequence: r.get::<_, i64>(0)? as u64,
                ordinal: r.get::<_, i64>(1)? as u64,
                observation,
            });
        }
        Ok(out)
    }
    /// Complete mixed stream for scientific comparisons; legacy payload bytes are not rewritten.
    pub fn recorded(
        &self,
        after: Option<(u64, u64)>,
        limit: usize,
    ) -> Result<Vec<(u64, u64, RecordedEvent)>> {
        let limit = crate::store::page_limit(limit)?;
        let (s, o) = match after {
            Some((s, o)) => (integer(s)?, integer(o)?),
            None => (-1, -1),
        };
        let sql = if self.social_available()? {
            "SELECT seq,ordinal,payload FROM events WHERE (seq,ordinal)>(?1,?2) UNION ALL SELECT seq,ordinal,payload FROM social_events WHERE (seq,ordinal)>(?1,?2) ORDER BY seq,ordinal LIMIT ?3"
        } else {
            "SELECT seq,ordinal,payload FROM events WHERE (seq,ordinal)>(?1,?2) ORDER BY seq,ordinal LIMIT ?3"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let mut rows = stmt.query(params![s, o, limit])?;
        let mut out = Vec::new();
        let mut bytes = 0;
        while let Some(r) = rows.next()? {
            let p: String = r.get(2)?;
            if p.len() > MAX_EVENT_BYTES {
                return Err(fail("oversized payload"));
            }
            bytes += p.len();
            if bytes > MAX_BATCH_BYTES {
                break;
            }
            out.push((
                r.get::<_, i64>(0)? as u64,
                r.get::<_, i64>(1)? as u64,
                serde_json::from_str(&p)?,
            ));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
