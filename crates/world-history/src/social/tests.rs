use super::*;
use crate::{conclude, status, Session, Store, WorldState};
use serde_json::json;
use sim_core::{
    history::social::{Evidence, Participant},
    sim::simulation::Simulation,
};
use tempfile::TempDir;
fn event(tick: u64, kind: &str) -> RecordedEvent {
    RecordedEvent::Social(SocialObservation {
        protocol: "social".into(),
        payload_version: 1,
        tick,
        kind: kind.into(),
        source: "targeted_fixture".into(),
        evidence: Evidence::StateTransition,
        individuals: vec![
            Participant {
                id: "person".into(),
                role: "actor".into(),
            },
            Participant {
                id: "other".into(),
                role: "other".into(),
            },
        ],
        communities: vec![
            Participant {
                id: "a".into(),
                role: "from".into(),
            },
            Participant {
                id: "b".into(),
                role: "to".into(),
            },
        ],
        data: json!({"fixture":true}),
    })
}
fn all(reader: &Reader) -> Vec<(u64, u64, RecordedEvent)> {
    let mut out = Vec::new();
    let mut cursor = None;
    loop {
        let page = reader.recorded(cursor, 37).unwrap();
        if page.is_empty() {
            break;
        }
        let last = page.last().unwrap();
        cursor = Some((last.0, last.1));
        out.extend(page);
    }
    out
}
#[test]
fn social_batches_are_atomic_idempotent_and_versioned() {
    let dir = TempDir::new().unwrap();
    let mut store = Store::create(dir.path(), 0, "test").unwrap();
    let e = event(0, "UnionFormed");
    store.append_recorded(0, 0, std::slice::from_ref(&e)).unwrap();
    store.append_recorded(0, 0, std::slice::from_ref(&e)).unwrap();
    let mut changed = e.clone();
    if let RecordedEvent::Social(e) = &mut changed {
        e.data = json!({"different":true});
    }
    assert!(store.append_recorded(0, 0, &[changed]).is_err());
    let mut invalid = event(1, "TreatyEstablished");
    if let RecordedEvent::Social(e) = &mut invalid {
        e.payload_version = 99;
    }
    assert!(store.append_recorded(1, 1, &[invalid]).is_err());
    assert_eq!(store.head().unwrap().0, 0);
    assert!(store.conn.execute("DELETE FROM social_events", []).is_err());
    assert!(store
        .conn
        .execute("UPDATE social_events SET kind='changed'", [])
        .is_err());
    assert_eq!(all(&Reader::open(dir.path()).unwrap()).len(), 1);
}
#[test]
fn social_and_community_queries_are_indexed_paged_and_survive_extinction() {
    let dir = TempDir::new().unwrap();
    let mut store = Store::create(dir.path(), 0, "test").unwrap();
    for (tick, kind) in [
        "UnionFormed",
        "MembershipChanged",
        "CommunityExtinct",
        "TreatyEstablished",
    ]
    .into_iter()
    .enumerate()
    {
        let mut e = event(tick as u64, kind);
        if let RecordedEvent::Social(s) = &mut e {
            if kind == "MembershipChanged" {
                s.individuals.truncate(1);
            }
            if kind == "CommunityExtinct" {
                s.individuals.clear();
                s.communities.truncate(1);
            }
            if kind == "TreatyEstablished" {
                s.individuals.clear();
            }
        }
        store.append_recorded(tick as u64, tick as u64, &[e]).unwrap();
    }
    let r = Reader::open(dir.path()).unwrap();
    assert_eq!(r.communities("", 10).unwrap().len(), 2);
    assert_eq!(
        r.social(
            SocialFilter {
                individual: Some("person"),
                other_individual: Some("other"),
                ..Default::default()
            },
            None,
            10
        )
        .unwrap()
        .len(),
        1
    );
    assert_eq!(
        r.social(
            SocialFilter {
                individual: Some("person"),
                memberships: true,
                ..Default::default()
            },
            None,
            10
        )
        .unwrap()
        .len(),
        1
    );
    assert_eq!(
        r.social(
            SocialFilter {
                community: Some("a"),
                other_community: Some("b"),
                ..Default::default()
            },
            None,
            10
        )
        .unwrap()
        .len(),
        3
    );
    assert_eq!(
        r.social(
            SocialFilter {
                conflicts: true,
                ..Default::default()
            },
            None,
            10
        )
        .unwrap()
        .len(),
        1
    );
    let mut cursor = None;
    let mut count = 0;
    loop {
        let p = r
            .social(
                SocialFilter {
                    community: Some("a"),
                    ..Default::default()
                },
                cursor,
                1,
            )
            .unwrap();
        if p.is_empty() {
            break;
        }
        assert_eq!(p.len(), 1);
        cursor = Some((p[0].sequence, p[0].ordinal));
        count += 1;
    }
    assert_eq!(count, 4);
    assert!(r.social(Default::default(), None, 1001).is_err());
    assert!(r.communities("", 0).is_err());
    // Actual SQLite index is available for the subject/cursor access pattern.
    let plan:String=store.conn.query_row("EXPLAIN QUERY PLAN SELECT seq,ordinal FROM social_parties WHERE scope='individual' AND id='person' AND (seq,ordinal)>(0,0) ORDER BY seq,ordinal LIMIT 10",[],|r|r.get(3)).unwrap();
    assert!(plan.contains("social_party_history"), "{plan}");
}
#[test]
fn repeated_roles_do_not_duplicate_shared_event_and_projection_rebuild_is_lossless() {
    let dir = TempDir::new().unwrap();
    let mut store = Store::create(dir.path(), 0, "test").unwrap();
    let mut e = event(0, "LeadershipChanged");
    if let RecordedEvent::Social(e) = &mut e {
        e.individuals.push(Participant {
            id: "person".into(),
            role: "former_leader".into(),
        });
    }
    store.append_recorded(0, 0, &[e]).unwrap();
    let r = Reader::open(dir.path()).unwrap();
    let before = all(&r);
    assert_eq!(
        r.social(
            SocialFilter {
                individual: Some("person"),
                ..Default::default()
            },
            None,
            10
        )
        .unwrap()
        .len(),
        1
    );
    store
        .conn
        .execute_batch("DELETE FROM communities; DELETE FROM social_parties;")
        .unwrap();
    store.rebuild_social_projections().unwrap();
    assert_eq!(all(&r), before);
    assert_eq!(
        r.social(
            SocialFilter {
                individual: Some("person"),
                ..Default::default()
            },
            None,
            10
        )
        .unwrap()
        .len(),
        1
    );
    assert_eq!(r.communities("", 10).unwrap().len(), 2);
}
#[test]
fn social_history_survives_restart_and_conclusion_without_changing_state_or_rng() {
    let dir = TempDir::new().unwrap();
    let mut plain = Simulation::new(7);
    let mut s = Session::create(dir.path(), Simulation::new(7)).unwrap();
    for _ in 0..605 {
        plain.tick();
        s.step().unwrap();
    }
    let expected = serde_json::to_vec(&plain.to_save_state()).unwrap();
    assert_eq!(
        expected,
        serde_json::to_vec(&s.simulation().to_save_state()).unwrap()
    );
    // Keep a durable tail beyond the last published checkpoint and recover it exactly.
    drop(s);
    let before = all(&Reader::open(dir.path()).unwrap());
    let s = Session::resume(dir.path()).unwrap();
    assert_eq!(
        expected,
        serde_json::to_vec(&s.simulation().to_save_state()).unwrap()
    );
    drop(s);
    let c = conclude(dir.path(), "social experiment complete").unwrap();
    assert_eq!(status(dir.path()).unwrap().state, WorldState::Concluded);
    assert!(Session::resume(dir.path()).is_err());
    assert_eq!(all(&Reader::open(dir.path()).unwrap()), before);
    let checkpoint = std::fs::read(dir.path().join("checkpoints").join(c.checkpoint.file)).unwrap();
    let final_sim = Simulation::from_checkpoint_bytes(0, &checkpoint).unwrap();
    assert_eq!(serde_json::to_vec(&final_sim.to_save_state()).unwrap(), expected);
}
#[test]
fn prior_format_reading_never_fabricates_social_history_or_reopens_a_concluded_world() {
    for version in [1, 2] {
        let dir = TempDir::new().unwrap();
        drop(Session::create(dir.path(), Simulation::new(0)).unwrap());
        crate::tests::legacy_vital_fixture(dir.path());
        let db = Connection::open(dir.path().join("world.sqlite")).unwrap();
        if version == 1 {
            db.execute_batch("DROP TRIGGER batches_no_append_after_conclusion; DROP TABLE lifecycle; PRAGMA user_version=1;").unwrap();
        }
        drop(db);
        let before = all(&Reader::open(dir.path()).unwrap());
        let r = Reader::open(dir.path()).unwrap();
        assert!(!r.social_available().unwrap());
        assert!(r.social(Default::default(), None, 10).unwrap().is_empty());
        assert_eq!(status(dir.path()).unwrap().archive_schema, version);
        conclude(dir.path(), "legacy retained").unwrap();
        assert_eq!(status(dir.path()).unwrap().state, WorldState::Concluded);
        assert!(!r.social_available().unwrap());
        assert_eq!(all(&r), before);
        assert!(Session::resume(dir.path()).is_err());
    }
}
#[test]
fn social_index_corruption_refuses_conclusion_but_can_be_rebuilt_before_sealing() {
    let dir = TempDir::new().unwrap();
    drop(Session::create(dir.path(), Simulation::new(0)).unwrap());
    let db = Connection::open(dir.path().join("world.sqlite")).unwrap();
    db.execute(
        "DELETE FROM social_parties WHERE seq=0 AND ordinal=(SELECT min(ordinal) FROM social_parties)",
        [],
    )
    .unwrap();
    drop(db);
    assert!(conclude(dir.path(), "must wait").is_err());
    assert_eq!(status(dir.path()).unwrap().state, WorldState::Suspended);
    let mut store = Store::open(dir.path()).unwrap();
    store.rebuild_social_projections().unwrap();
    drop(store);
    conclude(dir.path(), "must wait").unwrap();
    assert!(Store::open(dir.path()).is_err());
}
