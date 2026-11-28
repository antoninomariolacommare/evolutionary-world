use super::*;
use crate::sim::{
    growth::{deliver_births, PREGNANCY_DURATION},
    simulation::{History, Simulation},
};
use std::collections::VecDeque;
fn person(id: &str) -> Organism {
    Organism::new(
        id.into(),
        id.into(),
        50.,
        50.,
        1,
        String::new(),
        "clan".into(),
        100_000,
        Default::default(),
    )
}
fn pregnancy() -> Vec<Organism> {
    let mut mother = person("mother");
    mother.sex = crate::organism::organism::Sex::Female;
    mother.pregnant = true;
    mother.pregnancy_start = 0;
    mother.partner_id = Some("father".into());
    let father = person("father");
    let mut child = person("child");
    child.alive = false;
    child.age = 0;
    child.parent_id = "mother".into();
    child.father_id = Some("father".into());
    child.birth_tick = 10;
    vec![mother, father, child]
}
#[test]
fn delivery_uses_actual_tick_and_cancellation_is_not_death() {
    let mut people = pregnancy();
    let mut events = VecDeque::new();
    let mut history = History::default();
    let (_, before) = observe(100, || {
        deliver_births(&mut people, 100, &mut events, &mut history)
    })
    .unwrap();
    assert!(before.is_empty());
    let (_, born) = observe(PREGNANCY_DURATION, || {
        deliver_births(&mut people, PREGNANCY_DURATION, &mut events, &mut history)
    })
    .unwrap();
    assert_eq!(born.len(), 1);
    assert_eq!(born[0].kind, VitalKind::IndividualBorn);
    assert_eq!(born[0].tick, PREGNANCY_DURATION);
    assert_eq!(born[0].individual.engine_birth_tick, 10);
    assert_eq!(born[0].individual.father_id.as_deref(), Some("father"));
    people = pregnancy();
    people[0].alive = false;
    let (_, lost) = observe(50, || deliver_births(&mut people, 50, &mut events, &mut history)).unwrap();
    assert_eq!(lost.len(), 1);
    assert_eq!(lost[0].kind, VitalKind::PregnancyEnded);
}
#[test]
fn repeated_death_and_revival_are_separate_observations() {
    let mut sim = Simulation::new(42);
    sim.organisms.truncate(1);
    sim.organisms[0].age = 4000;
    sim.organisms[0].max_age = 100_000;
    let id = sim.organisms[0].id.clone();
    let mut kinds = Vec::new();
    for _ in 0..2 {
        for _ in 0..30 {
            let org = sim.organisms.iter_mut().find(|o| o.id == id).unwrap();
            org.health = -1.;
            org.energy = 0.8;
            org.hydration = 0.8;
            let (_, events) = observe(sim.tick_count + 1, || sim.tick()).unwrap();
            kinds.extend(
                events
                    .into_iter()
                    .filter(|e| e.individual.id == id)
                    .map(|e| e.kind),
            );
            if !sim.organisms.iter().find(|o| o.id == id).unwrap().alive {
                break;
            }
        }
        let org = sim.organisms.iter().find(|o| o.id == id).unwrap();
        assert!(!org.alive);
        let cmd = format!(r#"{{"cmd":"revive","x":{},"y":{}}}"#, org.x, org.y);
        let (applied, events) = observe(sim.tick_count, || sim.apply_command_json(&cmd)).unwrap();
        assert!(applied);
        kinds.extend(
            events
                .into_iter()
                .filter(|e| e.individual.id == id)
                .map(|e| e.kind),
        );
        // Exercise the next revival after the existing cooldown, without changing its rules.
        sim.tick_count += 3001;
    }
    assert_eq!(
        kinds,
        vec![
            VitalKind::IndividualDied,
            VitalKind::IndividualRevived,
            VitalKind::IndividualDied,
            VitalKind::IndividualRevived
        ]
    );
}
#[test]
fn collector_is_scoped_and_overflow_is_explicit() {
    let org = person("x");
    assert!(std::panic::catch_unwind(|| {
        let _ = observe(0, || panic!("test unwind"));
    })
    .is_err());
    assert!(observe(0, || observe(0, || ())).unwrap().0.is_err());
    let oversized = Organism {
        name: "x".repeat(MAX_BATCH_BYTES + 1),
        ..org
    };
    assert!(observe(0, || emit(
        &oversized,
        0,
        VitalKind::IndividualObserved,
        "test",
        None
    ))
    .is_err());
    assert!(observe(0, || ()).unwrap().1.is_empty());
}
