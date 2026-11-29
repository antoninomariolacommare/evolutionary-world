use super::*;
use crate::tests::Fault;
use sim_core::sim::simulation::Simulation;
use tempfile::TempDir;

fn bytes(sim: &Simulation) -> Vec<u8> {
    serde_json::to_vec(&sim.to_save_state()).unwrap()
}
fn events(dir: &Path) -> Vec<crate::EventRow> {
    Reader::open(dir).unwrap().events(None, None, 1000).unwrap()
}
fn legacy(dir: &Path, engine: &str) {
    crate::tests::legacy_vital_fixture(dir);
    let conn = Connection::open(dir.join("world.sqlite")).unwrap();
    conn.execute_batch(
        "DROP TRIGGER batches_no_append_after_conclusion; DROP TABLE lifecycle; PRAGMA user_version=1;",
    )
    .unwrap();
    conn.execute("UPDATE archive_meta SET engine_id=?", [engine])
        .unwrap();
    for name in ["manifest.json", "manifest.previous.json"] {
        let path = dir.join(name);
        if path.exists() {
            let mut v: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            v["engine_id"] = engine.into();
            std::fs::write(path, serde_json::to_vec(&v).unwrap()).unwrap();
        }
    }
}
#[test]
fn states_suspend_resume_and_conclude_preserve_checkpoint_rng_and_events() {
    let dir = TempDir::new().unwrap();
    let mut plain = Simulation::new(0);
    plain.set_population_limit(777);
    let copy = Simulation::from_checkpoint_bytes(42, &bytes(&plain)).unwrap();
    let mut session = Session::create(dir.path(), copy).unwrap();
    let active = status(dir.path()).unwrap();
    assert_eq!(active.state, WorldState::Active);
    assert_eq!(active.initial.seed, Some(0));
    assert_eq!(active.initial.configuration.unwrap()["population_limit"], 777);
    assert_eq!(
        active.initial.engine_version.as_deref(),
        Some(env!("HISTORY_ENGINE_VERSION"))
    );
    assert!(conclude(dir.path(), "busy").is_err());
    for _ in 0..4 {
        session.step().unwrap();
        plain.tick();
    }
    drop(session); // crash-like drop: no final checkpoint, durable tail remains
    assert_eq!(status(dir.path()).unwrap().state, WorldState::Suspended);
    let resumed = Session::resume(dir.path()).unwrap();
    assert_eq!(bytes(&plain), bytes(resumed.simulation()));
    drop(resumed);
    let before = events(dir.path());
    let c = conclude(dir.path(), "experiment complete").unwrap();
    assert_eq!(c.checkpoint.tick, 4);
    assert_eq!(c.seed, 0);
    assert_eq!(
        c.statistics["population"],
        plain.organisms.iter().filter(|o| o.alive).count()
    );
    let final_bytes = std::fs::read(dir.path().join("checkpoints").join(&c.checkpoint.file)).unwrap();
    let restored = Simulation::from_checkpoint_bytes(0, &final_bytes).unwrap();
    assert_eq!(bytes(&plain), bytes(&restored));
    assert_eq!(events(dir.path()), before);
    assert_eq!(status(dir.path()).unwrap().state, WorldState::Concluded);
    assert!(Session::resume(dir.path())
        .err()
        .unwrap()
        .to_string()
        .contains("CONCLUDED"));
    assert!(Store::open(dir.path()).is_err());
    let reader = Reader::open(dir.path()).unwrap();
    let person = reader.individuals("", 1).unwrap().remove(0);
    assert!(reader.individual(&person.individual.id).unwrap().is_some());
    reader.parents(&person.individual.id).unwrap();
    reader.children(&person.individual.id, "", 1).unwrap();
    assert_eq!(
        conclude(dir.path(), "experiment complete").unwrap().checkpoint,
        c.checkpoint
    );
    assert!(conclude(dir.path(), "different reason").is_err());
    let db = Connection::open(dir.path().join("world.sqlite")).unwrap();
    assert!(db
        .execute("UPDATE lifecycle SET conclusion_json=NULL", [])
        .is_err());
    assert!(db
        .execute("INSERT INTO batches VALUES (9999,9999,'x',0)", [])
        .is_err());
}
#[test]
fn interrupted_conclusion_has_one_durable_commit_point() {
    for fault in [
        Fault::BeforeFile,
        Fault::AfterFile,
        Fault::AfterAssociation,
        Fault::BeforeManifest,
        Fault::AfterManifest,
        Fault::BeforeConclusion,
        Fault::AfterConclusion,
    ] {
        let dir = TempDir::new().unwrap();
        let mut s = Session::create(dir.path(), Simulation::new(7)).unwrap();
        s.step().unwrap();
        let expected = bytes(s.simulation());
        drop(s);
        let before = events(dir.path());
        let mut store = Store::open_archive(dir.path()).unwrap();
        store.fault = Some(fault);
        assert!(conclude_store(store, "test interruption").is_err(), "{fault:?}");
        let state = status(dir.path()).unwrap();
        assert_eq!(
            state.state,
            if fault == Fault::AfterConclusion {
                WorldState::Concluded
            } else {
                WorldState::Suspended
            },
            "{fault:?}"
        );
        let c = conclude(dir.path(), "test interruption").unwrap();
        assert_eq!(events(dir.path()), before);
        let restored = Simulation::from_checkpoint_bytes(
            0,
            &std::fs::read(dir.path().join("checkpoints").join(c.checkpoint.file)).unwrap(),
        )
        .unwrap();
        assert_eq!(bytes(&restored), expected);
    }
}
#[test]
fn legacy_incompatible_tail_is_not_replayed_or_relabelled() {
    let dir = TempDir::new().unwrap();
    let mut s = Session::create(dir.path(), Simulation::new(42)).unwrap();
    s.step().unwrap();
    drop(s);
    legacy(dir.path(), "phase-2.1-original-engine");
    let before = events(dir.path());
    let manifest = std::fs::read(dir.path().join("manifest.json")).unwrap();
    assert!(!status(dir.path()).unwrap().engine_matches);
    assert!(Session::resume(dir.path()).is_err());
    let error = conclude(dir.path(), "engine upgrade").unwrap_err().to_string();
    assert!(error.contains("original executable"), "{error}");
    assert_eq!(status(dir.path()).unwrap().archive_schema, 1);
    assert_eq!(status(dir.path()).unwrap().engine_id, "phase-2.1-original-engine");
    assert_eq!(events(dir.path()), before);
    assert_eq!(std::fs::read(dir.path().join("manifest.json")).unwrap(), manifest);
}
#[test]
fn coordinated_legacy_archive_can_be_sealed_without_its_engine() {
    let dir = TempDir::new().unwrap();
    let mut s = Session::create(dir.path(), Simulation::new(0)).unwrap();
    s.step().unwrap();
    let checkpoint = s.checkpoint().unwrap();
    drop(s);
    legacy(dir.path(), "phase-2.1-original-engine");
    let before = events(dir.path());
    let cp = std::fs::read(dir.path().join("checkpoints").join(&checkpoint.file)).unwrap();
    let initial = status(dir.path()).unwrap();
    assert_eq!(initial.archive_schema, 1);
    assert!(initial.initial.seed.is_none());
    // Migration and permanent marker share the transaction, including on failure.
    let mut store = Store::open_archive(dir.path()).unwrap();
    store.fault = Some(Fault::BeforeConclusion);
    assert!(conclude_store(store, "original engine retired").is_err());
    assert_eq!(status(dir.path()).unwrap().archive_schema, 1);
    conclude(dir.path(), "original engine retired").unwrap();
    let final_state = status(dir.path()).unwrap();
    assert_eq!(final_state.archive_schema, 2);
    assert_eq!(final_state.state, WorldState::Concluded);
    assert_eq!(final_state.world_id, initial.world_id);
    assert_eq!(final_state.engine_id, initial.engine_id);
    assert!(final_state.initial.configuration.is_none());
    assert_eq!(final_state.conclusion.unwrap().seed, 0);
    assert_eq!(events(dir.path()), before);
    assert_eq!(
        std::fs::read(dir.path().join("checkpoints").join(checkpoint.file)).unwrap(),
        cp
    );
    assert!(Session::resume(dir.path()).is_err());
}
#[test]
fn independent_experiments_with_same_seed_keep_distinct_identities() {
    let a = TempDir::new().unwrap();
    let b = TempDir::new().unwrap();
    let sa = Session::create(a.path(), Simulation::new(42)).unwrap();
    let sb = Session::create(b.path(), Simulation::new(42)).unwrap();
    assert_eq!(bytes(sa.simulation()), bytes(sb.simulation()));
    assert_ne!(
        status(a.path()).unwrap().world_id,
        status(b.path()).unwrap().world_id
    );
    assert_ne!(
        status(a.path()).unwrap().timeline_id,
        status(b.path()).unwrap().timeline_id
    );
    drop(sa);
    conclude(a.path(), "finished").unwrap();
    assert_eq!(status(b.path()).unwrap().state, WorldState::Active);
    assert!(Session::create(a.path(), Simulation::new(42)).is_err());
}
#[test]
fn corrupt_confirmed_history_prevents_conclusion_without_discarding_data() {
    let dir = TempDir::new().unwrap();
    let mut s = Session::create(dir.path(), Simulation::new(1)).unwrap();
    s.step().unwrap();
    s.checkpoint().unwrap();
    drop(s);
    let conn = Connection::open(dir.path().join("world.sqlite")).unwrap();
    conn.execute("UPDATE batches SET digest='damaged' WHERE seq=0", [])
        .unwrap();
    drop(conn);
    let before = events(dir.path());
    assert!(conclude(dir.path(), "must fail").is_err());
    assert_eq!(status(dir.path()).unwrap().state, WorldState::Suspended);
    assert_eq!(events(dir.path()), before);
    assert!(conclude(dir.path(), "   ").is_err());
}
#[test]
fn conclusion_write_error_does_not_seal_world() {
    let dir = TempDir::new().unwrap();
    drop(Session::create(dir.path(), Simulation::new(0)).unwrap());
    let store = Store::open_archive(dir.path()).unwrap();
    store.conn.pragma_update(None, "query_only", true).unwrap();
    assert!(conclude_store(store, "write failure").is_err());
    assert_eq!(status(dir.path()).unwrap().state, WorldState::Suspended);
    assert!(Session::resume(dir.path()).is_ok());
}

#[test]
fn damaged_biography_projection_is_not_sealed() {
    let dir = TempDir::new().unwrap();
    drop(Session::create(dir.path(), Simulation::new(0)).unwrap());
    let db = Connection::open(dir.path().join("world.sqlite")).unwrap();
    db.execute(
        "UPDATE individuals SET initial_payload='{}' WHERE id=(SELECT min(id) FROM individuals)",
        [],
    )
    .unwrap();
    drop(db);
    assert!(conclude(dir.path(), "must preserve evidence")
        .unwrap_err()
        .to_string()
        .contains("projection"));
    assert_eq!(status(dir.path()).unwrap().state, WorldState::Suspended);
}
