//! One isolated Linux process per seed. The observer never mutates the world.
use serde_json::json;
use sim_core::sim::simulation::Simulation;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
fn main() {
    let seed = std::env::args().nth(1).unwrap().parse().unwrap();
    let ticks: u32 = std::env::args().nth(2).unwrap().parse().unwrap();
    let mut sim = Simulation::new(seed);
    let mut prunes = 0usize;
    let mut duration = Duration::ZERO;
    for _ in 0..ticks {
        // Only ordinary age-based decay can take a living agent from >120
        // to ~80 rows here. Check both ends, excluding dead/removed bodies.
        let due: Vec<_> = sim
            .organisms
            .iter()
            .enumerate()
            .filter(|(_, o)| o.alive && (o.age + 1).is_multiple_of(100) && o.q_table.len() > 120)
            .map(|(i, o)| (i, o.id.clone()))
            .collect();
        let start = Instant::now();
        sim.tick();
        duration += start.elapsed();
        for (i, id) in due {
            let agent = sim
                .organisms
                .get(i)
                .filter(|o| o.id == id)
                .or_else(|| sim.organisms.iter().find(|o| o.id == id));
            if agent.is_some_and(|o| o.q_table.len() >= 80 && o.q_table.len() <= 82) {
                prunes += 1;
            }
        }
    }
    let mut rows = Vec::new();
    let mut memories = BTreeMap::new();
    let mut cells = 0;
    for o in sim.organisms.iter().filter(|o| o.alive) {
        rows.push(o.q_table.len());
        cells += o.q_table.values().map(Vec::len).sum::<usize>();
        for m in &o.memories.entries {
            *memories.entry(m.kind.label()).or_insert(0) += 1;
        }
    }
    rows.sort_unstable();
    let rss = std::fs::read_to_string("/proc/self/status").unwrap();
    let peak_kib: u64 = rss
        .lines()
        .find(|s| s.starts_with("VmHWM:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    println!(
        "{}",
        json!({"seed":seed,"ticks":ticks,"living":rows.len(),"births":sim.history.births,
        "deaths":sim.history.deaths_by_year.iter().sum::<u32>(),"q_rows_sorted":rows,"q_cells":cells,
        "observed_prunes":prunes,"memories":memories,"ms_per_tick":duration.as_secs_f64()*1000./ticks as f64,"peak_kib":peak_kib})
    );
}
