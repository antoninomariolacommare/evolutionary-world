//! Structured observations of existing social transitions. Never consulted by decisions.
use super::*;
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RecordedEvent {
    Vital(Observation),
    Social(SocialObservation),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Participant {
    pub id: String,
    pub role: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Evidence {
    ObservedState,
    StateTransition,
    SubjectiveRecord,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialObservation {
    pub protocol: String,
    pub payload_version: u32,
    pub tick: u64,
    pub kind: String,
    pub source: String,
    pub evidence: Evidence,
    pub individuals: Vec<Participant>,
    pub communities: Vec<Participant>,
    pub data: Value,
}
impl RecordedEvent {
    pub fn tick(&self) -> u64 {
        match self {
            Self::Vital(e) => e.tick,
            Self::Social(e) => e.tick,
        }
    }
}
/// Construct payloads only when collection is active. All subjects use source IDs.
pub(crate) fn record(
    tick: u64,
    kind: &str,
    source: &str,
    evidence: Evidence,
    individuals: &[(&str, &str)],
    communities: &[(&str, &str)],
    data: impl FnOnce() -> Value,
) {
    if !enabled() {
        return;
    }
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        let Some(b) = c.as_mut() else { return };
        if b.overflow {
            return;
        }
        if individuals.len() + communities.len() > 4096
            || individuals
                .iter()
                .chain(communities)
                .any(|(id, role)| id.is_empty() || id.len() > 4096 || role.len() > 128)
        {
            b.overflow = true;
            return;
        }
        let parties = |values: &[(&str, &str)]| {
            values
                .iter()
                .map(|(id, role)| Participant {
                    id: (*id).into(),
                    role: (*role).into(),
                })
                .collect()
        };
        let event = SocialObservation {
            protocol: "social".into(),
            payload_version: 1,
            tick,
            kind: kind.into(),
            source: source.into(),
            evidence,
            individuals: parties(individuals),
            communities: parties(communities),
            data: data(),
        };
        let size = serde_json::to_vec(&event)
            .expect("serializable social observation")
            .len();
        if size > MAX_EVENT_BYTES
            || b.events.len() >= MAX_BATCH_EVENTS
            || b.bytes.saturating_add(size) > MAX_BATCH_BYTES
        {
            b.overflow = true;
            return;
        }
        b.bytes += size;
        b.events.push(RecordedEvent::Social(event));
    });
}
pub(crate) fn pair(tick: u64, kind: &str, source: &str, a: &str, b: &str, evidence: Evidence) {
    record(
        tick,
        kind,
        source,
        evidence,
        &[(a, "actor"), (b, "other")],
        &[],
        || json!({}),
    );
}
pub(crate) fn membership(o: &Organism, to: &str, tick: u64, source: &str) {
    if !enabled() || o.lineage_id == to {
        return;
    }
    let mut groups = Vec::new();
    if !o.lineage_id.is_empty() {
        groups.push((o.lineage_id.as_str(), "from"));
    }
    if !to.is_empty() {
        groups.push((to, "to"));
    }
    record(
        tick,
        "MembershipChanged",
        source,
        Evidence::StateTransition,
        &[(&o.id, "member")],
        &groups,
        || json!({"from":o.lineage_id,"to":to}),
    );
}
pub(super) fn vital_context(o: &Organism, tick: u64, kind: &VitalKind, source: &str) {
    if !enabled() || o.lineage_id.is_empty() {
        return;
    }
    let observed = matches!(
        kind,
        VitalKind::IndividualObserved | VitalKind::IndividualBorn | VitalKind::IndividualRevived
    ) && o.alive;
    if observed || *kind == VitalKind::IndividualDied {
        record(
            tick,
            if observed {
                "MembershipObserved"
            } else {
                "MembershipInactive"
            },
            source,
            if observed {
                Evidence::ObservedState
            } else {
                Evidence::StateTransition
            },
            &[(&o.id, "member")],
            &[(&o.lineage_id, "community")],
            || json!({"cause":kind}),
        );
    }
    if *kind == VitalKind::IndividualDied && o.is_leader {
        record(
            tick,
            "LeaderDied",
            source,
            Evidence::StateTransition,
            &[(&o.id, "leader")],
            &[(&o.lineage_id, "community")],
            || json!({}),
        );
    }
}
pub(crate) fn battle(b: &crate::sim::warfare::Battle, tick: u64, kind: &str) {
    if !enabled() {
        return;
    }
    let groups: Vec<_> = b
        .attackers
        .iter()
        .map(|id| (id.as_str(), "attacker"))
        .chain(b.defenders.iter().map(|id| (id.as_str(), "defender")))
        .collect();
    let people: Vec<_> = b
        .attacker_orgs
        .iter()
        .map(|id| (id.as_str(), "attacker"))
        .chain(b.defender_orgs.iter().map(|id| (id.as_str(), "defender")))
        .collect();
    record(
        tick,
        kind,
        "warfare.battle",
        if kind == "BattleObserved" {
            Evidence::ObservedState
        } else {
            Evidence::StateTransition
        },
        &people,
        &groups,
        || json!({"battle_id":b.id,"scale":b.scale,"location":b.location,"started_tick":b.started_tick,"ended_tick":b.ended_tick,"outcome":b.outcome,"casualties_a":b.casualties_a,"casualties_d":b.casualties_d}),
    );
}
pub(crate) fn treaty(t: &crate::sim::warfare::Treaty, tick: u64, kind: &str, source: &str) {
    record(
        tick,
        kind,
        source,
        Evidence::StateTransition,
        &[],
        &[(&t.lineage_a, "first"), (&t.lineage_b, "second")],
        || json!({"kind":t.kind,"signed_tick":t.signed_tick,"expires_tick":t.expires_tick}),
    );
}
pub(crate) fn leadership(
    tick: u64,
    source: &str,
    community: &str,
    old: Option<&str>,
    new: Option<&str>,
    old_council: &[String],
    new_council: &[String],
) {
    if !enabled() || (old == new && old_council == new_council) {
        return;
    }
    let mut people = Vec::new();
    if let Some(id) = old {
        people.push((id, "former_leader"));
    }
    if let Some(id) = new {
        people.push((id, "leader"));
    }
    people.extend(old_council.iter().map(|id| (id.as_str(), "former_council")));
    people.extend(new_council.iter().map(|id| (id.as_str(), "council")));
    record(
        tick,
        "LeadershipChanged",
        source,
        Evidence::StateTransition,
        &people,
        &[(community, "community")],
        || json!({"old":old,"new":new,"old_council":old_council,"new_council":new_council}),
    );
}
pub(super) fn baseline(sim: &crate::sim::simulation::Simulation) {
    use std::collections::BTreeSet;
    let groups: BTreeSet<_> = sim
        .organisms
        .iter()
        .filter(|o| o.alive && !o.lineage_id.is_empty())
        .map(|o| o.lineage_id.as_str())
        .collect();
    for id in groups {
        record(
            sim.tick_count,
            "CommunityObserved",
            "archive.initial_census",
            Evidence::ObservedState,
            &[],
            &[(id, "community")],
            || json!({"name":sim.lineage_names.get(id)}),
        );
    }
    for treaty in &sim.treaties {
        record(
            sim.tick_count,
            "TreatyObserved",
            "archive.initial_census",
            Evidence::ObservedState,
            &[],
            &[(&treaty.lineage_a, "first"), (&treaty.lineage_b, "second")],
            || json!({"kind":treaty.kind,"signed_tick":treaty.signed_tick,"expires_tick":treaty.expires_tick}),
        );
    }
    for b in &sim.battles {
        battle(b, sim.tick_count, "BattleObserved");
    }
    let mut governments: Vec<_> = sim.governments.iter().collect();
    governments.sort_by(|a, b| a.0.cmp(b.0));
    for (id, g) in governments {
        let mut people = Vec::new();
        if let Some(leader) = &g.leader_id {
            people.push((leader.as_str(), "leader"));
        }
        people.extend(g.council_ids.iter().map(|id| (id.as_str(), "council")));
        record(
            sim.tick_count,
            "GovernmentObserved",
            "archive.initial_census",
            Evidence::ObservedState,
            &people,
            &[(id.as_str(), "community")],
            || json!({"kind":g.kind}),
        );
    }
    for o in sim.organisms.iter().filter(|o| o.alive) {
        if let Some(id) = &o.partner_id {
            pair(
                sim.tick_count,
                "PartnerObserved",
                "archive.initial_census",
                &o.id,
                id,
                Evidence::ObservedState,
            );
        }
        let mut friends: Vec<_> = o.friends.keys().collect();
        friends.sort();
        for id in friends {
            pair(
                sim.tick_count,
                "FriendshipObserved",
                "archive.initial_census",
                &o.id,
                id,
                Evidence::SubjectiveRecord,
            );
        }
    }
}

#[cfg(test)]
mod tests;
