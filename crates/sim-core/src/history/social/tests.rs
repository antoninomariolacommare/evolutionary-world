use super::*;
use crate::sim::simulation::Simulation;
use crate::sim::warfare::*;
fn socials(events: Vec<RecordedEvent>) -> Vec<SocialObservation> {
    events
        .into_iter()
        .filter_map(|e| {
            if let RecordedEvent::Social(s) = e {
                Some(s)
            } else {
                None
            }
        })
        .collect()
}
#[test]
fn friendship_capacity_is_not_a_breakup_and_reacknowledgment_is_subjective() {
    let mut sim = Simulation::new(42);
    let o = &mut sim.organisms[0];
    let (_, events) = observe_all(1, || {
        for i in 0..40 {
            o.add_friend(&format!("friend-{i}"), "same name", 1);
        }
        o.add_friend("friend-39", "same name", 1);
        o.trim_social_maps();
    })
    .unwrap();
    let events = socials(events);
    assert_eq!(events.len(), 40);
    assert!(events
        .iter()
        .all(|e| e.kind == "FriendshipAcknowledged" && e.evidence == Evidence::SubjectiveRecord));
    assert_eq!(events[0].individuals[1].id, "friend-0");
    assert!(o.friends.len() <= 20);
}
#[test]
fn split_and_extinction_are_community_facts_not_biological_genealogy() {
    let mut sim = Simulation::new(42);
    sim.organisms.truncate(4);
    for o in &mut sim.organisms {
        o.lineage_id = "old".into();
        o.alive = true;
        o.age = 2000;
        o.x = 50.;
        o.y = 50.;
    }
    let parents: Vec<_> = sim
        .organisms
        .iter()
        .map(|o| (o.parent_id.clone(), o.father_id.clone()))
        .collect();
    let (_, events) = observe_all(0, || sim.fork_new_tribe(0, 150, 150)).unwrap();
    let events = socials(events);
    assert_eq!(events.iter().filter(|e| e.kind == "CommunitySplit").count(), 1);
    assert_eq!(events.iter().filter(|e| e.kind == "MembershipChanged").count(), 4);
    assert_eq!(
        parents,
        sim.organisms
            .iter()
            .map(|o| (o.parent_id.clone(), o.father_id.clone()))
            .collect::<Vec<_>>()
    );
    sim.rebuild_lineage_aggregates();
    for o in &mut sim.organisms {
        o.alive = false;
    }
    let (_, events) = observe_all(1, || {
        sim.rebuild_lineage_aggregates();
        sim.rebuild_lineage_aggregates();
    })
    .unwrap();
    assert_eq!(
        socials(events)
            .iter()
            .filter(|e| e.kind == "CommunityExtinct")
            .count(),
        1
    );
}
#[test]
fn treaties_have_one_source_and_no_noop_renewal_events() {
    let mut treaties = Vec::new();
    let mut people = Vec::new();
    let (_, events) = observe_all(10, || {
        assert!(establish_treaty(
            &mut treaties,
            &mut people,
            "a",
            "b",
            TreatyKind::Alliance,
            10,
            20
        ));
        assert!(establish_treaty(
            &mut treaties,
            &mut people,
            "a",
            "b",
            TreatyKind::Alliance,
            10,
            20
        ));
        establish_treaty(&mut treaties, &mut people, "a", "b", TreatyKind::Alliance, 11, 30);
        declare_hostilities(&mut treaties, &mut people, "a", "b", 12, 0.4);
        establish_treaty(&mut treaties, &mut people, "a", "b", TreatyKind::Trade, 13, 15);
        consolidate_treaties(&mut treaties, 15);
        consolidate_treaties(&mut treaties, 15);
    })
    .unwrap();
    assert_eq!(
        socials(events)
            .iter()
            .map(|e| e.kind.as_str())
            .collect::<Vec<_>>(),
        vec![
            "TreatyEstablished",
            "TreatyRenewed",
            "TreatyBroken",
            "HostilitiesDeclared",
            "TreatyEstablished",
            "TreatyExpired"
        ]
    );
}
#[test]
fn battle_start_is_single_despite_mirrored_chronicle_and_end_has_ids() {
    use rand::SeedableRng;
    let mut sim = Simulation::new(91);
    sim.organisms.truncate(4);
    for (i, o) in sim.organisms.iter_mut().enumerate() {
        o.alive = true;
        o.health = 0.01;
        o.lineage_id = if i < 2 { "a" } else { "b" }.into();
        o.x = 50.;
        o.y = 50.;
    }
    let ids: Vec<_> = sim.organisms.iter().map(|o| o.id.clone()).collect();
    let mut battles = vec![Battle {
        id: "battle-1".into(),
        attackers: vec!["a".into()],
        defenders: vec!["b".into()],
        attacker_orgs: ids[..2].to_vec(),
        defender_orgs: ids[2..].to_vec(),
        scale: BattleScale::Skirmish,
        location: (50, 50),
        started_tick: 0,
        ended_tick: None,
        casualties_a: 0,
        casualties_d: 0,
        outcome: None,
        initial_a: 2,
        initial_d: 2,
    }];
    let (_, events) = observe_all(0, || sim.chronicle_battle(&battles[0])).unwrap();
    let events = socials(events);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "BattleStarted");
    assert_eq!(events[0].individuals.len(), 4);
    let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(7);
    let (_, events) = observe_all(40, || {
        tick_battles(
            40,
            &mut rng,
            &mut battles,
            &mut sim.treaties,
            &mut sim.organisms,
            &mut sim.events,
            &mut sim.history,
            BattleInstitutions {
                lineage_eras: &Default::default(),
                governments: &Default::default(),
                buildings: &[],
                field_fortifications: &[],
                grid: &sim.grid,
            },
        )
    })
    .unwrap();
    let ends: Vec<_> = socials(events)
        .into_iter()
        .filter(|e| e.kind == "BattleEnded")
        .collect();
    assert_eq!(ends.len(), 1);
    assert_eq!(ends[0].data["battle_id"], "battle-1");
}
#[test]
fn social_collector_has_explicit_shared_byte_and_participant_limits() {
    assert!(observe_all(0, || record(
        0,
        "test",
        "test",
        Evidence::ObservedState,
        &[],
        &[],
        || json!({"text":"x".repeat(MAX_EVENT_BYTES+1)})
    ))
    .is_err());
    let subjects = vec![("id", "role"); 4097];
    assert!(observe_all(0, || record(
        0,
        "test",
        "test",
        Evidence::ObservedState,
        &subjects,
        &[],
        || json!({})
    ))
    .is_err());
    assert!(observe_all(0, || ()).unwrap().1.is_empty());
}

#[test]
fn arriving_couples_are_recorded_when_their_pair_links_are_set() {
    let mut sim = Simulation::new(42);
    let before = sim.organisms.len();
    let (_, events) = observe_all(0, || sim.spawn_immigrant_tribe()).unwrap();
    let events = socials(events);
    let arrived = sim.organisms.len() - before;
    assert!(arrived >= 8);
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == "UnionFormed" && e.source == "spawn.arrival_pair")
            .count(),
        arrived / 2
    );
    assert_eq!(events.iter().filter(|e| e.kind == "CommunityFormed").count(), 1);
}
