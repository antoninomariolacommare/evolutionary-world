use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde_json::{json, Value};
use sim_core::{
    organism::{
        memory::{MemoryEntry, MemoryKind, MemoryStore},
        organism::{Organism, QRowExt},
        skills::{Skill, Skills},
        traits::Traits,
    },
    sim::{actions, buildings::BuildingList, simulation::Simulation, social, spatial::SpatialIndex},
    world::{grid::WorldGrid, tiles::Tile},
};
use std::collections::BTreeMap;
fn person(id: &str) -> Organism {
    let mut o = Organism::new(
        id.into(),
        id.into(),
        50.,
        50.,
        0,
        String::new(),
        "group".into(),
        5000,
        Traits::default(),
    );
    o.age = 2000;
    o.energy = 0.8;
    o.hydration = 0.8;
    o.health = 0.9;
    o.home_x = 50.;
    o.home_y = 50.;
    o
}
fn ground() -> WorldGrid {
    let mut g = WorldGrid::new(4);
    for x in 30..=70 {
        for y in 30..=70 {
            g.set(x, y, Tile::Sand);
            g.hazard[WorldGrid::idx(x, y)] = 0.;
        }
    }
    g
}
fn choices(o: &Organism, g: &WorldGrid, state: &str, eps: f32, n: u64) -> Vec<usize> {
    (0..n)
        .map(|seed| {
            o.choose_action(
                g,
                &BuildingList::new(),
                100,
                eps,
                &[],
                false,
                0,
                &mut ChaCha8Rng::seed_from_u64(seed),
                false,
                state,
                &[12, 24],
            )
            .0
        })
        .collect()
}
fn dist(xs: &[usize]) -> BTreeMap<String, usize> {
    let mut d = BTreeMap::new();
    for x in xs {
        *d.entry(x.to_string()).or_default() += 1;
    }
    d
}
fn choice_pair(a: &Organism, b: &Organism, g: &WorldGrid, s: &str, eps: f32) -> Value {
    let x = choices(a, g, s, eps, 4096);
    let y = choices(b, g, s, eps, 4096);
    json!({"samples":x.len(),"same_random_seeds":true,"a":dist(&x),"b":dist(&y),"different":x.iter().zip(&y).filter(|(a,b)|a!=b).count()})
}
fn bytes(s: &Simulation) -> Vec<u8> {
    serde_json::to_vec(&s.to_save_state()).unwrap()
}
fn main() {
    let g = ground();
    let mut results = BTreeMap::<String, Value>::new();
    let (mut low, mut high) = (person("same"), person("same"));
    low.traits.curiosity = 0.1;
    high.traits.curiosity = 0.9;
    for o in [&mut low, &mut high] {
        o.q_table.insert("state".into(), vec![(12, 0.3)]);
    }
    results.insert(
        "01_personality_choice_curiosity".into(),
        choice_pair(&low, &high, &g, "state", 0.6),
    );
    let (mut good, mut bad) = (person("same"), person("same"));
    for _ in 0..30 {
        good.learn_transition("state", 12, 0.2, "missing", None, Some(true), false);
        bad.learn_transition("state", 12, -0.2, "missing", None, Some(false), false);
    }
    results.insert("02_different_experiences".into(),json!({"positive_q":good.q_table["state"].get_q(12),"negative_q":bad.q_table["state"].get_q(12),"choice":choice_pair(&good,&bad,&g,"state",0.)}));
    let mut slow = person("same");
    slow.traits.memory_strength = 0.1;
    let mut fast = person("same");
    fast.traits.memory_strength = 0.9;
    slow.learn("state", 12, 0.2, "missing");
    fast.learn("state", 12, 0.2, "missing");
    results.insert(
        "03_learning_rates".into(),
        json!({"slow_q":slow.q_table["state"].get_q(12),"fast_q":fast.q_table["state"].get_q(12)}),
    );
    let mut memory = person("same");
    for i in 0..30 {
        memory.memories.insert(MemoryEntry::new(
            MemoryKind::Episode,
            format!("unique experience {i}"),
            100 + i,
        ));
    }
    let mut selected = BTreeMap::new();
    for tick in 0..100 {
        let text = memory
            .memories
            .pick_for_reflection(None)
            .unwrap()
            .kind
            .label()
            .to_string();
        *selected.entry(text).or_insert(0) += 1;
        memory.reflect_internally(1000 + tick);
    }
    results.insert("04_autobiographical_capacity".into(),json!({"total":memory.memories.len(),"core":memory.memories.entries.iter().filter(|m|m.kind==MemoryKind::Core).count(),"noncore":memory.memories.entries.iter().filter(|m|m.kind!=MemoryKind::Core).count(),"reflection_selected":selected,"heirloom_available_in_top4":memory.memories.top(4).iter().any(|m|!matches!(m.kind,MemoryKind::Core|MemoryKind::Dream))}));
    let (mut textual_a, mut textual_b) = (person("same"), person("same"));
    textual_a.memories.entries.clear();
    textual_b.memories.entries.clear();
    textual_a
        .memories
        .insert(MemoryEntry::new(MemoryKind::Episode, "a good past", 1).with_emotion(3));
    textual_b
        .memories
        .insert(MemoryEntry::new(MemoryKind::Episode, "a bad past", 1).with_emotion(-3));
    let only_text = choice_pair(&textual_a, &textual_b, &g, "state", 0.3);
    assert_eq!(only_text["different"], 0);
    results.insert("05_text_only_immediate_choice".into(), only_text);
    let mut ms = MemoryStore::default();
    ms.insert(
        MemoryEntry::new(MemoryKind::Bond, "talked with Alex about work", 10)
            .with_related("person-a")
            .with_emotion(-2),
    );
    ms.insert(
        MemoryEntry::new(MemoryKind::Bond, "talked with Alex about work", 20)
            .with_related("person-b")
            .with_emotion(3),
    );
    results.insert(
        "06_memory_dedup_identity_collision".into(),
        json!({"input_distinct_people":2,"output_entries":ms.entries}),
    );
    let mut forgetting = person("same");
    for i in 0..120 {
        forgetting
            .q_table
            .insert(format!("positive-{i}"), vec![(12, 0.1)]);
    }
    forgetting.q_table.insert("danger".into(), vec![(12, -1.)]);
    let before = dist(&choices(&forgetting, &g, "danger", 0., 4096));
    forgetting.decay_memory(50);
    let after = dist(&choices(&forgetting, &g, "danger", 0., 4096));
    results.insert("07_negative_experience_pruning".into(),json!({"rows_after":forgetting.q_table.len(),"negative_row_retained":forgetting.q_table.contains_key("danger"),"choices_before":before,"choices_after":after,"samples_each":4096}));
    let mut dread = Skills::default();
    dread.set_feeling(Skill::Fishing, -0.6);
    let mut timeline = vec![];
    for day in 0..=101 {
        if [0, 25, 50, 51, 100, 101].contains(&day) {
            timeline.push(json!({"day":day,"feeling":dread.feeling(Skill::Fishing),"dreads":dread.dreads(Skill::Fishing),"choice_pull":dread.pull(28)}));
        }
        dread.ease_dread();
    }
    results.insert("08_emotional_work_memory".into(), json!(timeline));
    let mut relation = person("owner");
    for tick in 0..20 {
        relation.record_conversation_outcome("other", "other-group", "Other", "excited", None, tick);
    }
    let positive =
        json!({"trust":relation.org_trust["other"],"friend":relation.friends.contains_key("other")});
    for tick in 20..40 {
        relation.record_conversation_outcome("other", "other-group", "Other", "argue", None, tick);
    }
    results.insert("09_repeated_interactions".into(),json!({"after_20_positive":positive,"after_20_arguments":{"trust":relation.org_trust["other"],"friend":relation.friends.contains_key("other"),"memories":relation.memories.entries}}));
    let mut people = vec![person("speaker"), person("trusting"), person("skeptic")];
    people[0].lineage_id = "a".into();
    for i in [1, 2] {
        people[i].x = 50. + i as f32;
        people[i].lineage_id = "b".into();
        let recipient_id = people[i].id.clone();
        people[0].org_trust.insert(recipient_id, 0.7);
    }
    people[0].lineage_attitudes.insert("b".into(), 0.45);
    people[0].food_memory.insert((60, 50), 0.9);
    people[0].danger_memory.insert((60, 60), 0.7);
    people[1].org_trust.insert("speaker".into(), 0.6);
    people[2].org_trust.insert("speaker".into(), -0.6);
    let spatial = SpatialIndex::build(&people, 10);
    let mut rng = ChaCha8Rng::seed_from_u64(42);
    social::social_knowledge_share(0, &mut people, &spatial, 42, &mut rng);
    let first = people[1].danger_memory[&(60, 60)];
    for tick in 43..63 {
        social::social_knowledge_share(0, &mut people, &spatial, tick, &mut rng);
    }
    results.insert("10_subjective_knowledge_transfer".into(),json!({"trusting_food":people[1].food_memory[&(60,50)],"skeptic_food":people[2].food_memory[&(60,50)],"trusting_danger_first":first,"trusting_danger_after_21":people[1].danger_memory[&(60,60)],"skeptic_danger":people[2].danger_memory[&(60,60)]}));
    let mut sim = Simulation::new(42);
    sim.organisms = vec![person("parent"), person("child"), person("stranger")];
    sim.organisms[0].skills.set(Skill::Fishing, 0.8);
    sim.organisms[1].age = 1000;
    sim.organisms[1].parent_id = "parent".into();
    sim.organisms[1].lineage_id = "child-group".into();
    sim.organisms[2].lineage_id = "foreign".into();
    for tick in 0..100 {
        sim.tick_count = tick;
        sim.practise_skill(0, Skill::Fishing, true, &[1, 2]);
    }
    results.insert("11_teaching_by_example".into(),json!({"after_successes":100,"worker":sim.organisms[0].skills.level(Skill::Fishing),"child":sim.organisms[1].skills.level(Skill::Fishing),"unbonded_stranger":sim.organisms[2].skills.level(Skill::Fishing),"observations":sim.lessons_watched}));
    let mut templates = vec![];
    for action in [2323, 2324, 2326, 2262] {
        let mut s = Simulation::new(42);
        s.organisms = vec![person("p"), person("other")];
        s.organisms[0].comfort = 0.5;
        s.organisms[0].org_trust.insert("other".into(), -0.6);
        s.organisms[0].q_table.insert("failed".into(), vec![(12, -1.)]);
        let before = serde_json::to_value(s.to_save_state()).unwrap();
        let spatial = SpatialIndex::build(&s.organisms, 10);
        let reward = actions::try_apply(&mut s, 0, action, 50, 50, &spatial);
        let after = serde_json::to_value(s.to_save_state()).unwrap();
        let a = before["organisms"][0].as_object().unwrap();
        let b = after["organisms"][0].as_object().unwrap();
        let changed: Vec<_> = a
            .keys()
            .chain(b.keys())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter(|k| a.get(*k) != b.get(*k))
            .collect();
        templates.push(json!({"action":action,"reward":reward,"changed_person_fields":changed,"trust":s.organisms[0].org_trust["other"],"failed_q":s.organisms[0].q_table["failed"].get_q(12),"comfort":s.organisms[0].comfort}));
    }
    results.insert("12_named_actions_effects".into(), json!(templates));
    let mut s = Simulation::new(42);
    s.organisms[0].record_conversation_outcome("fixture", "group", "Fixture", "argue", None, 0);
    s.organisms[0].learn("diagnostic", 12, -0.2, "next");
    s.organisms[0].skills.set(Skill::Fishing, 0.12345679);
    s.organisms[0].skills.set_feeling(Skill::Fishing, -0.3456789);
    let saved = bytes(&s);
    let mut resumed = Simulation::from_checkpoint_bytes(0, &saved).unwrap();
    assert_eq!(bytes(&resumed), saved);
    for _ in 0..100 {
        s.tick();
        resumed.tick();
    }
    assert_eq!(bytes(&s), bytes(&resumed));
    results.insert("13_cognitive_checkpoint_continuity".into(),json!({"complete_checkpoint_equal_on_load":true,"complete_checkpoint_equal_after_ticks":100,"raw_skill_and_feelings_roundtrip":true}));
    let mut clone_a = Simulation::new(7);
    let mut clone_b = Simulation::from_checkpoint_bytes(0, &bytes(&clone_a)).unwrap();
    for _ in 0..20 {
        clone_a.organisms[0].learn("diagnostic", 24, 0.5, "missing");
        clone_b.organisms[0].learn("diagnostic", 24, -0.5, "missing");
    }
    let id = clone_a.organisms[0].id.clone();
    for _ in 0..600 {
        clone_a.tick();
        clone_b.tick();
    }
    let a = clone_a.organisms.iter().find(|o| o.id == id).unwrap();
    let b = clone_b.organisms.iter().find(|o| o.id == id).unwrap();
    results.insert("14_experience_retention_after_600_ticks".into(),json!({"a_q":a.q_table.get("diagnostic").map(|r|r.get_q(24)),"b_q":b.q_table.get("diagnostic").map(|r|r.get_q(24)),"a_xy":[a.x,a.y],"b_xy":[b.x,b.y],"whole_checkpoint_equal":bytes(&clone_a)==bytes(&clone_b),"note":"Artificial Q state key is not naturally perceived: this probes retention, not a behavioural causal trajectory."}));
    results.insert("15_fixed_struct_sizes".into(),json!({"organism_inline_bytes":std::mem::size_of::<Organism>(),"memory_entry_inline_bytes":std::mem::size_of::<MemoryEntry>(),"skills_inline_bytes":std::mem::size_of::<Skills>(),"excludes_heap_allocations":true}));

    let mut probes = vec![];
    for (name, f) in [
        (
            "analyze_mistake",
            actions::self_improvement::analyze_mistake::apply as fn(&mut actions::ctx::ActionCtx) -> f32,
        ),
        (
            "plan_next_attempt",
            actions::self_improvement::plan_next_attempt::apply,
        ),
        (
            "sleep_to_consolidate",
            actions::self_improvement::sleep_to_consolidate::apply,
        ),
        ("rebuild_trust", actions::relationships_deep::rebuild_trust::apply),
    ] {
        let mut s = Simulation::new(42);
        s.organisms = vec![person("p"), person("other")];
        s.organisms[0].comfort = 0.5;
        s.organisms[0].org_trust.insert("other".into(), -0.6);
        s.organisms[0].q_table.insert("failed".into(), vec![(12, -1.)]);
        let before = serde_json::to_value(s.to_save_state()).unwrap();
        let spatial = SpatialIndex::build(&s.organisms, 10);
        let reward = f(&mut actions::ctx::ActionCtx::new(&mut s, 0, 50, 50, &spatial));
        let after = serde_json::to_value(s.to_save_state()).unwrap();
        let a = before["organisms"][0].as_object().unwrap();
        let b = after["organisms"][0].as_object().unwrap();
        let changed: Vec<_> = a
            .keys()
            .chain(b.keys())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .filter(|k| a.get(*k) != b.get(*k))
            .collect();
        probes.push(json!({"handler":name,"direct_call_bypasses_eligibility":true,"reward":reward,"changed_person_fields":changed,"trust":s.organisms[0].org_trust["other"],"failed_q":s.organisms[0].q_table["failed"].get_q(12),"comfort":s.organisms[0].comfort}));
    }
    results.insert("16_direct_handler_effects".into(), json!(probes));
    let mut p = vec![person("donor"), person("recipient")];
    let mut events = std::collections::VecDeque::new();
    p[1].energy = 0.2;
    let spatial = SpatialIndex::build(&p, 10);
    let reward = social::share_food(0, &mut p, &spatial, 200, &mut events, &mut vec![]);
    let coop = json!({"reward":reward,"donor_energy":p[0].energy,"recipient_energy":p[1].energy,"donor_trust":p[0].org_trust["recipient"],"recipient_trust":p[1].org_trust["donor"]});
    p[1].lineage_id = "foreign".into();
    let mut history = Simulation::new(42).history;
    let reward = social::challenge_stranger(0, &mut p, &spatial, 201, &mut events, &mut history);
    results.insert("17_cooperation_then_conflict".into(),json!({"after_meal":coop,"after_conflict":{"reward":reward,"recipient_trust":p[1].org_trust["donor"],"recipient_health":p[1].health,"recipient_danger":p[1].danger_memory.get(&(50,50))}}));
    let mut fixed = vec![person("source"), person("receiver")];
    fixed[0].danger_memory.insert((60, 60), 0.7);
    let spatial = SpatialIndex::build(&fixed, 10);
    let mut rng = ChaCha8Rng::seed_from_u64(42);
    let mut first = 0.;
    for tick in 0..20 {
        for o in &mut fixed {
            o.org_trust.clear();
            o.friends.clear();
        }
        social::social_knowledge_share(0, &mut fixed, &spatial, tick, &mut rng);
        if tick == 0 {
            first = fixed[1].danger_memory[&(60, 60)];
        }
    }
    assert_eq!(first, fixed[1].danger_memory[&(60, 60)]);
    results.insert("18_repeated_hearsay_fixed_trust".into(),json!({"claims":20,"trust_and_friendship_reset_before_each_claim":true,"first":first,"last":fixed[1].danger_memory[&(60,60)]}));
    let mut rehabilitated = person("same");
    for i in 0..120 {
        rehabilitated.q_table.insert(format!("weak-{i}"), vec![(12, 0.1)]);
    }
    rehabilitated.q_table.insert("good".into(), vec![(12, 1.)]);
    rehabilitated.q_table.insert("bad".into(), vec![(12, -1.)]);
    rehabilitated.decay_memory(50);
    let initial = dist(&choices(&rehabilitated, &g, "bad", 0., 4096));
    let positive = dist(&choices(&rehabilitated, &g, "good", 0., 4096));
    for _ in 0..30 {
        rehabilitated.learn_transition("bad", 12, 0.2, "missing", None, Some(true), false);
    }
    results.insert("19_rehabilitation".into(),json!({"after_prune_bad":initial,"after_prune_good":positive,"after_30_successes":dist(&choices(&rehabilitated,&g,"bad",0.,4096))}));
    println!("{}", serde_json::to_string_pretty(&results).unwrap());
}
