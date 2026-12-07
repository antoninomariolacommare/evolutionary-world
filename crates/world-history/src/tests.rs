use super::*;
use sim_core::{
    history::{observe_existing, Observation, VitalKind},
    organism::organism::Organism,
    sim::simulation::Simulation,
};
use tempfile::TempDir;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    BeforeConclusion,
    AfterConclusion,
    BeforeFile,
    AfterFile,
    AfterAssociation,
    BeforeManifest,
    AfterManifest,
    BeforeBatchCommit,
    AfterBatchCommit,
}
impl Store {
    pub(crate) fn trip(&self, stage: Fault) -> Result<()> {
        if self.fault == Some(stage) {
            if stage == Fault::BeforeFile {
                return Err(std::io::Error::from_raw_os_error(28).into());
            }
            return Err(fail(format!("simulated interruption at {stage:?}")));
        }
        Ok(())
    }
}
fn checkpoint(sim: &Simulation) -> Vec<u8> {
    serde_json::to_vec(&sim.to_save_state()).unwrap()
}
fn same(a: &Simulation, b: &Simulation) {
    let a = checkpoint(a);
    let b = checkpoint(b);
    assert_eq!(
        digest(&a),
        digest(&b),
        "complete authoritative checkpoint differs"
    );
    let a: serde_json::Value = serde_json::from_slice(&a).unwrap();
    let b: serde_json::Value = serde_json::from_slice(&b).unwrap();
    assert!(a.get("rng").is_some(), "RNG separately checked");
    assert_eq!(a["rng"], b["rng"]);
}
fn census() -> (Simulation, Vec<Observation>) {
    let s = Simulation::new(42);
    let e = observe_existing(&s).unwrap();
    (s, e)
}

#[test]
fn sqlite_migration_preserves_legacy_memories_and_rejects_future_schema() {
    let dir = TempDir::new().unwrap();
    let c = rusqlite::Connection::open(dir.path().join("world.sqlite")).unwrap();
    c.execute_batch("CREATE TABLE memories(text TEXT); INSERT INTO memories VALUES ('legacy');")
        .unwrap();
    drop(c);
    let s = Store::create(dir.path(), 0, "test").unwrap();
    assert_eq!(
        s.conn
            .query_row("SELECT text FROM memories", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "legacy"
    );
    s.conn.pragma_update(None, "user_version", 99).unwrap();
    drop(s);
    assert!(Store::open(dir.path()).is_err());
    assert!(Reader::open(dir.path()).is_err());
}
#[test]
fn retries_are_idempotent_conflicts_are_errors_and_events_are_immutable() {
    let dir = TempDir::new().unwrap();
    let (_, events) = census();
    let mut s = Store::create(dir.path(), 0, "test").unwrap();
    s.append(0, 0, &events).unwrap();
    s.append(0, 0, &events).unwrap();
    let count: i64 = s
        .conn
        .query_row("SELECT count(*) FROM events", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, events.len() as i64);
    let mut changed = events;
    changed[0].individual.name.push('!');
    assert!(s
        .append(0, 0, &changed)
        .unwrap_err()
        .to_string()
        .contains("divergence"));
    assert!(s.conn.execute("UPDATE events SET source='changed'", []).is_err());
    assert!(s.conn.execute("DELETE FROM events", []).is_err());
    assert!(Store::open(dir.path()).is_err(), "second writer rejected");
}
#[test]
fn full_checkpoint_and_rng_are_neutral_for_multiple_seeds_and_resume() {
    for seed in [0, 1, 7] {
        let dir = TempDir::new().unwrap();
        let mut plain = Simulation::new(seed);
        plain.set_population_limit(777);
        let initial = Simulation::from_checkpoint_bytes(0, &checkpoint(&plain)).unwrap();
        let mut s = Session::create(dir.path(), initial).unwrap();
        same(&plain, s.simulation());
        for _ in 0..599 {
            plain.tick();
            s.step().unwrap();
        }
        s.checkpoint().unwrap();
        drop(s);
        let mut s = Session::resume(dir.path()).unwrap();
        same(&plain, s.simulation());
        for _ in 0..205 {
            plain.tick();
            s.step().unwrap();
        }
        same(&plain, s.simulation());
    }
}

#[test]
fn observer_frames_preserve_checkpoint_and_history() {
    let quiet_dir = TempDir::new().unwrap();
    let observed_dir = TempDir::new().unwrap();
    let mut quiet = Session::create(quiet_dir.path(), Simulation::new(42)).unwrap();
    let mut observed = Session::create(observed_dir.path(), Simulation::new(42)).unwrap();
    for _ in 0..80 {
        let _ = observed.observer_frame();
        quiet.step().unwrap();
        observed.step().unwrap();
    }
    same(quiet.simulation(), observed.simulation());
    assert_eq!(
        quiet.checkpoint().unwrap().batch_digest,
        observed.checkpoint().unwrap().batch_digest
    );
}
#[test]
fn seed_42_continues_at_6001_and_6100_with_identical_history() {
    let continuous = TempDir::new().unwrap();
    let resumed = TempDir::new().unwrap();
    let mut plain = Simulation::new(42);
    let mut s = Session::create(continuous.path(), Simulation::new(42)).unwrap();
    for _ in 0..6000 {
        plain.tick();
        s.step().unwrap();
    }
    same(&plain, s.simulation());
    s.checkpoint().unwrap();
    // SQLite backup at a quiet boundary, not copying a live WAL database.
    s.store
        .conn
        .execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")
        .unwrap();
    copy_dir(continuous.path(), resumed.path());
    drop(s);
    let mut s = Session::resume(resumed.path()).unwrap();
    same(&plain, s.simulation());
    let mut continuous = Session::resume(continuous.path()).unwrap();
    for step in 1..=100 {
        plain.tick();
        s.step().unwrap();
        continuous.step().unwrap();
        if step == 1 || step == 100 {
            same(&plain, s.simulation());
        }
    }
    same(continuous.simulation(), s.simulation());
    let a = Reader::open(&continuous.store.dir).unwrap();
    let b = Reader::open(resumed.path()).unwrap();
    let mut all_cursor = None;
    loop {
        let left = a.recorded(all_cursor, 100).unwrap();
        assert_eq!(
            left,
            b.recorded(all_cursor, 100).unwrap(),
            "complete social + vital stream"
        );
        if left.is_empty() {
            break;
        }
        let last = left.last().unwrap();
        all_cursor = Some((last.0, last.1));
    }

    let mut cursor = None;
    loop {
        let left = a.events(None, cursor, 100).unwrap();
        let right = b.events(None, cursor, 100).unwrap();
        assert_eq!(left, right);
        if left.is_empty() {
            break;
        }
        let last = left.last().unwrap();
        cursor = Some((last.sequence, last.ordinal));
    }
}
fn copy_dir(source: &std::path::Path, target: &std::path::Path) {
    for e in std::fs::read_dir(source).unwrap() {
        let e = e.unwrap();
        let out = target.join(e.file_name());
        if e.path().is_dir() {
            std::fs::create_dir_all(&out).unwrap();
            copy_dir(&e.path(), &out)
        } else {
            std::fs::copy(e.path(), out).unwrap();
        }
    }
}
#[test]
fn all_checkpoint_interruption_windows_preserve_the_confirmed_tail() {
    for fault in [
        Fault::BeforeFile,
        Fault::AfterFile,
        Fault::AfterAssociation,
        Fault::BeforeManifest,
        Fault::AfterManifest,
    ] {
        let dir = TempDir::new().unwrap();
        let mut s = Session::create(dir.path(), Simulation::new(7)).unwrap();
        s.step().unwrap();
        s.checkpoint().unwrap();
        s.step().unwrap();
        let expected = checkpoint(s.simulation());
        s.store.fault = Some(fault);
        assert!(s.checkpoint().is_err());
        assert!(s.step().is_err());
        drop(s);
        let recovered = Session::resume(dir.path()).unwrap();
        assert_eq!(
            digest(&expected),
            digest(&checkpoint(recovered.simulation())),
            "{fault:?}"
        );
        assert_eq!(recovered.position(), 2);
    }
}
#[test]
fn batch_transaction_before_and_after_commit_are_recoverable() {
    for fault in [Fault::BeforeBatchCommit, Fault::AfterBatchCommit] {
        let dir = TempDir::new().unwrap();
        let mut s = Session::create(dir.path(), Simulation::new(7)).unwrap();
        s.store.fault = Some(fault);
        assert!(s.step().is_err());
        assert!(s.step().is_err());
        drop(s);
        let recovered = Session::resume(dir.path()).unwrap();
        assert_eq!(
            recovered.position(),
            if fault == Fault::AfterBatchCommit { 1 } else { 0 }
        );
    }
}
#[test]
fn corrupt_latest_checkpoint_falls_back_but_incompatible_archive_is_refused() {
    let dir = TempDir::new().unwrap();
    let mut s = Session::create(dir.path(), Simulation::new(1)).unwrap();
    s.step().unwrap();
    let c = s.checkpoint().unwrap();
    let expected = checkpoint(s.simulation());
    std::fs::write(dir.path().join("checkpoints").join(c.file), b"corrupt").unwrap();
    drop(s);
    let recovered = Session::resume(dir.path()).unwrap();
    assert_eq!(digest(&expected), digest(&checkpoint(recovered.simulation())));
    drop(recovered);
    let c = rusqlite::Connection::open(dir.path().join("world.sqlite")).unwrap();
    c.execute("UPDATE archive_meta SET engine_id='incompatible'", [])
        .unwrap();
    drop(c);
    assert!(Session::resume(dir.path()).is_err());
}
#[test]
fn missing_or_mismatched_archive_and_checkpoint_are_not_repaired_silently() {
    let dir = TempDir::new().unwrap();
    let s = Session::create(dir.path(), Simulation::new(0)).unwrap();
    drop(s);
    let manifest = dir.path().join("manifest.json");
    let mut m: serde_json::Value = serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
    m["world_id"] = "another-world".into();
    std::fs::write(&manifest, serde_json::to_vec(&m).unwrap()).unwrap();
    assert!(Session::resume(dir.path()).is_err());
    std::fs::remove_file(dir.path().join("world.sqlite")).unwrap();
    assert!(Session::resume(dir.path()).is_err());
    assert!(!dir.path().join("world.sqlite").exists());
}
#[test]
fn sqlite_full_rolls_back_without_partial_events() {
    let dir = TempDir::new().unwrap();
    let (_, mut events) = census();
    let mut s = Store::create(dir.path(), 0, "test").unwrap();
    s.append(0, 0, &events).unwrap();
    let pages: i64 = s
        .conn
        .pragma_query_value(None, "page_count", |r| r.get(0))
        .unwrap();
    s.conn.pragma_update(None, "max_page_count", pages).unwrap();
    for e in &mut events {
        e.tick = 1;
        e.kind = VitalKind::IndividualDied;
        e.individual.alive = false;
        e.individual.name = "large".repeat(2_000);
    }
    let error = s.append(1, 1, &events).unwrap_err();
    assert!(error.to_string().contains("full"), "{error}");
    assert_eq!(s.head().unwrap().0, 0);
    s.conn.pragma_update(None, "max_page_count", 1_000_000).unwrap();
    s.append(1, 1, &events).unwrap();
}
#[test]
fn sqlite_readonly_error_poisoning_requires_restart() {
    let dir = TempDir::new().unwrap();
    let mut s = Session::create(dir.path(), Simulation::new(0)).unwrap();
    s.store.conn.pragma_update(None, "query_only", true).unwrap();
    assert!(s.step().is_err());
    assert!(s.checkpoint().is_err());
    drop(s);
    assert_eq!(Session::resume(dir.path()).unwrap().position(), 0);
}
#[test]
fn biography_and_genealogy_survive_removal_with_bounded_pages() {
    let dir = TempDir::new().unwrap();
    let mut sim = Simulation::new(42);
    sim.tick_count = 1199;
    let mut dead = Vec::new();
    for i in 0..1001 {
        let mut o = Organism::new(
            format!("ancestor-{i:04}"),
            format!("Ancestor {i}"),
            50.,
            50.,
            i + 1,
            if i > 0 {
                format!("ancestor-{:04}", i - 1)
            } else {
                String::new()
            },
            "clan".into(),
            9000,
            Default::default(),
        );
        o.alive = false;
        o.age = 9000;
        dead.push(o);
    }
    sim.organisms[0]
        .friends
        .insert("ancestor-0000".into(), "Ancestor 0".into());
    dead.append(&mut sim.organisms);
    sim.organisms = dead;
    let mut s = Session::create(dir.path(), sim).unwrap();
    s.step().unwrap();
    assert!(!s.simulation().organisms.iter().any(|o| o.id == "ancestor-0000"));
    let r = Reader::open(dir.path()).unwrap();
    assert!(r.individual("ancestor-0000").unwrap().is_some());
    assert_eq!(
        r.social(
            crate::SocialFilter {
                individual: Some("ancestor-0000"),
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
        r.children("ancestor-0000", "", 10).unwrap(),
        vec!["ancestor-0001"]
    );
    assert_eq!(
        r.parents("ancestor-1000").unwrap(),
        vec![("mother".into(), "ancestor-0999".into())]
    );
    let mut after = String::new();
    let mut count = 0;
    loop {
        let page = r.individuals(&after, 17).unwrap();
        assert!(page.len() <= 17);
        if page.is_empty() {
            break;
        }
        after = page.last().unwrap().individual.id.clone();
        count += page.len();
    }
    assert!(count >= 1001);
    assert!(r.events(None, None, 1001).is_err());
    assert!(r.individuals("", 0).is_err());
    assert_eq!(
        r.events(Some("ancestor-0000"), None, 10).unwrap()[0]
            .observation
            .kind,
        VitalKind::IndividualObserved
    );
}
#[test]
fn existing_v8_is_an_observed_baseline_not_invented_births() {
    let dir = TempDir::new().unwrap();
    let mut sim = Simulation::new(0);
    sim.tick_n(50);
    let bytes = checkpoint(&sim);
    let loaded = Simulation::from_checkpoint_bytes(42, &bytes).unwrap();
    let s = Session::create(dir.path(), loaded).unwrap();
    same(&sim, s.simulation());
    let r = Reader::open(dir.path()).unwrap();
    assert!(r
        .events(None, None, 1000)
        .unwrap()
        .iter()
        .all(|e| e.observation.kind == VitalKind::IndividualObserved && e.observation.tick == 50));
}

#[test]
fn all_vital_kinds_round_trip_with_repeated_deaths_and_parentage() {
    let dir = TempDir::new().unwrap();
    let (_, events) = census();
    let mut event = events[0].clone();
    event.individual.id = "child".into();
    event.individual.mother_id = Some("mother".into());
    event.individual.father_id = Some("father".into());
    let mut store = Store::create(dir.path(), 0, "test").unwrap();
    let kinds = [
        VitalKind::IndividualObserved,
        VitalKind::IndividualBorn,
        VitalKind::IndividualDied,
        VitalKind::IndividualRevived,
        VitalKind::IndividualDied,
        VitalKind::PregnancyEnded,
    ];
    for (seq, kind) in kinds.iter().enumerate() {
        event.tick = seq as u64;
        event.kind = kind.clone();
        store
            .append(seq as u64, event.tick, std::slice::from_ref(&event))
            .unwrap();
        store
            .append(seq as u64, event.tick, std::slice::from_ref(&event))
            .unwrap();
    }
    let reader = Reader::open(dir.path()).unwrap();
    assert_eq!(
        reader
            .events(Some("child"), None, 10)
            .unwrap()
            .into_iter()
            .map(|e| e.observation.kind)
            .collect::<Vec<_>>(),
        kinds
    );
    assert_eq!(reader.parents("child").unwrap().len(), 2);
    assert_eq!(reader.children("father", "", 10).unwrap(), vec!["child"]);
}

#[test]
fn confirmed_tail_divergence_is_refused_without_appending_or_deleting() {
    let dir = TempDir::new().unwrap();
    let mut s = Session::create(dir.path(), Simulation::new(0)).unwrap();
    s.step().unwrap();
    s.store
        .conn
        .execute("UPDATE batches SET digest='corrupt' WHERE seq=1", [])
        .unwrap();
    drop(s);
    let error = Session::resume(dir.path())
        .err()
        .expect("mismatched tail must fail");
    assert!(error.to_string().contains("divergence"), "{error}");
    let db = rusqlite::Connection::open(dir.path().join("world.sqlite")).unwrap();
    assert_eq!(
        db.query_row("SELECT max(seq) FROM batches", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn reused_engine_ids_are_rejected_instead_of_merging_lives() {
    let dir = TempDir::new().unwrap();
    let (_, mut events) = census();
    let mut s = Store::create(dir.path(), 0, "test").unwrap();
    s.append(0, 0, &events).unwrap();
    events[0].tick = 1;
    assert!(s
        .append(1, 1, &events[..1])
        .unwrap_err()
        .to_string()
        .contains("ID reused"));
    assert_eq!(s.head().unwrap().0, 0);
}

/// Build an authentic legacy *fixture*: omit social records, compact ordinals and
/// recompute the old vital-only batch chain. Never used on user archives.
pub(crate) fn legacy_vital_fixture(dir: &std::path::Path) {
    use rusqlite::params;
    let mut db = rusqlite::Connection::open(dir.join("world.sqlite")).unwrap();
    let tx = db.transaction().unwrap();
    tx.execute_batch("DROP TRIGGER vital_position_unique; DROP TABLE social_parties; DROP TABLE communities; DROP TABLE social_events; DROP TRIGGER events_no_update; PRAGMA user_version=2;").unwrap();
    let batches: Vec<(i64, i64)> = {
        let mut s = tx.prepare("SELECT seq,tick FROM batches ORDER BY seq").unwrap();
        s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    let mut previous = "origin".to_string();
    for (seq, tick) in batches {
        let events: Vec<(i64, String)> = {
            let mut s = tx
                .prepare("SELECT ordinal,payload FROM events WHERE seq=? ORDER BY ordinal")
                .unwrap();
            s.query_map([seq], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
                .collect::<rusqlite::Result<_>>()
                .unwrap()
        };
        for (i, (old, _)) in events.iter().enumerate() {
            tx.execute(
                "UPDATE events SET ordinal=? WHERE seq=? AND ordinal=?",
                params![i as i64, seq, old],
            )
            .unwrap();
        }
        let payloads: Vec<_> = events.iter().map(|(_, p)| p).collect();
        let hash = digest(&serde_json::to_vec(&(&previous, seq, tick, &payloads)).unwrap());
        tx.execute(
            "UPDATE batches SET digest=?,event_count=? WHERE seq=?",
            params![hash, events.len() as i64, seq],
        )
        .unwrap();
        tx.execute(
            "UPDATE checkpoints SET batch_digest=? WHERE seq=?",
            params![hash, seq],
        )
        .unwrap();
        previous = hash;
    }
    tx.execute_batch("CREATE TRIGGER events_no_update BEFORE UPDATE ON events BEGIN SELECT RAISE(ABORT, 'immutable history event'); END;").unwrap();
    tx.commit().unwrap();
    for name in ["manifest.json", "manifest.previous.json"] {
        let path = dir.join(name);
        if !path.exists() {
            continue;
        }
        let mut m: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        for key in ["current", "previous"] {
            if let Some(seq) = m[key]["sequence"].as_i64() {
                let hash: String = db
                    .query_row("SELECT digest FROM batches WHERE seq=?", [seq], |r| r.get(0))
                    .unwrap();
                m[key]["batch_digest"] = hash.into();
            }
        }
        std::fs::write(path, serde_json::to_vec(&m).unwrap()).unwrap();
    }
}
