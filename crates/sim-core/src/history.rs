//! Write-only lifecycle observations. No persistence, RNG, or simulation state lives here.
//!
//! Lifecycle mutations currently run on the calling thread, after parallel decisions join.
//! A scoped thread-local collector avoids adding observer fields to every organism/checkpoint.
//! Never emit from Rayon workers: their completion order is not simulation order.
use crate::organism::organism::Organism;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
pub mod social;
pub use social::{RecordedEvent, SocialObservation};

pub const MAX_BATCH_EVENTS: usize = 65_536;
pub const MAX_BATCH_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_EVENT_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VitalKind {
    IndividualObserved,
    IndividualBorn,
    PregnancyEnded,
    IndividualDied,
    IndividualRevived,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Individual {
    pub id: String,
    pub name: String,
    pub surname: String,
    pub custom_name: Option<String>,
    pub mother_id: Option<String>,
    pub father_id: Option<String>,
    pub lineage_id: String,
    pub generation: u32,
    pub alive: bool,
    pub pending_birth: bool,
    pub age: u32,
    /// Engine field, NOT an assertion about actual delivery time.
    pub engine_birth_tick: u64,
    pub position: [f32; 2],
}

impl From<&Organism> for Individual {
    fn from(o: &Organism) -> Self {
        Self {
            id: o.id.clone(),
            name: o.name.clone(),
            surname: o.surname.clone(),
            custom_name: o.custom_name.clone(),
            mother_id: (!o.parent_id.is_empty()).then(|| o.parent_id.clone()),
            father_id: o.father_id.clone(),
            lineage_id: o.lineage_id.clone(),
            generation: o.generation,
            alive: o.alive,
            pending_birth: !o.alive && o.age == 0 && !o.parent_id.is_empty() && o.father_id.is_some(),
            age: o.age,
            engine_birth_tick: o.birth_tick,
            position: [o.x, o.y],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub payload_version: u32,
    pub tick: u64,
    pub kind: VitalKind,
    pub source: String,
    pub individual: Individual,
    pub reason: Option<String>,
}

#[derive(Default)]
struct Buffer {
    tick: u64,
    events: Vec<RecordedEvent>,
    bytes: usize,
    overflow: bool,
}
thread_local! { static COLLECTOR: RefCell<Option<Buffer>> = const { RefCell::new(None) }; }

/// Capture a single serial engine operation, including repeated transitions within it.
/// Overflow is an error, never a partially successful historical recording.
pub fn observe<T>(tick: u64, operation: impl FnOnce() -> T) -> Result<(T, Vec<Observation>), String> {
    observe_all(tick, operation).map(|(value, events)| {
        (
            value,
            events
                .into_iter()
                .filter_map(|e| match e {
                    RecordedEvent::Vital(v) => Some(v),
                    RecordedEvent::Social(_) => None,
                })
                .collect(),
        )
    })
}

/// Complete ordered observer stream, sharing the original collector limits.
pub fn observe_all<T>(tick: u64, operation: impl FnOnce() -> T) -> Result<(T, Vec<RecordedEvent>), String> {
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        if c.is_some() {
            return Err(String::from("nested history observation is unsupported"));
        }
        *c = Some(Buffer {
            tick,
            ..Default::default()
        });
        Ok(())
    })?;
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            COLLECTOR.with(|c| *c.borrow_mut() = None);
        }
    }
    let _reset = Reset;
    let result = operation();
    let buffer = COLLECTOR.with(|c| c.borrow_mut().take().unwrap());
    if buffer.overflow {
        return Err("history observation batch capacity exceeded".into());
    }
    Ok((result, buffer.events))
}

/// Emission only copies already decided facts. Disabled collection allocates nothing.
pub(crate) fn emit(o: &Organism, tick: u64, kind: VitalKind, source: &str, reason: Option<&str>) {
    COLLECTOR.with(|c| {
        let mut c = c.borrow_mut();
        let Some(b) = c.as_mut() else { return };
        if b.overflow {
            return;
        }
        let text_bytes = [&o.id, &o.name, &o.surname, &o.lineage_id, &o.parent_id]
            .iter()
            .map(|s| s.len())
            .sum::<usize>()
            .saturating_add(o.custom_name.as_ref().map_or(0, String::len))
            .saturating_add(o.father_id.as_ref().map_or(0, String::len))
            .saturating_add(source.len())
            .saturating_add(reason.map_or(0, str::len));
        if text_bytes.saturating_mul(6).saturating_add(4096) > MAX_EVENT_BYTES {
            b.overflow = true;
            return;
        }
        let e = Observation {
            payload_version: 1,
            tick,
            kind: kind.clone(),
            source: source.into(),
            individual: Individual::from(o),
            reason: reason.map(str::to_owned),
        };
        let size = serde_json::to_vec(&e)
            .expect("finite lifecycle observation")
            .len();
        if b.events.len() >= MAX_BATCH_EVENTS || b.bytes.saturating_add(size) > MAX_BATCH_BYTES {
            b.overflow = true;
            return;
        }
        b.bytes += size;
        b.events.push(RecordedEvent::Vital(e));
    });
    social::vital_context(o, tick, &kind, source);
}

/// The initial census asserts only what is present at the observation boundary.
pub fn observe_existing(sim: &crate::sim::simulation::Simulation) -> Result<Vec<Observation>, String> {
    observe(sim.tick_count, || {
        for o in &sim.organisms {
            emit(
                o,
                sim.tick_count,
                VitalKind::IndividualObserved,
                "archive.initial_census",
                None,
            );
        }
    })
    .map(|(_, events)| events)
}

pub fn execution_flavor() -> &'static str {
    if cfg!(feature = "parallel") {
        "parallel"
    } else {
        "serial"
    }
}

#[cfg(test)]
mod tests;

pub(crate) fn observation_tick() -> u64 {
    COLLECTOR.with(|c| c.borrow().as_ref().map_or(0, |b| b.tick))
}

/// Is observation enabled on this serial mutation thread?
pub(crate) fn enabled() -> bool {
    COLLECTOR.with(|c| c.borrow().is_some())
}

pub fn observe_world(sim: &crate::sim::simulation::Simulation) -> Result<Vec<RecordedEvent>, String> {
    observe_all(sim.tick_count, || {
        for o in &sim.organisms {
            emit(
                o,
                sim.tick_count,
                VitalKind::IndividualObserved,
                "archive.initial_census",
                None,
            );
        }
        social::baseline(sim);
    })
    .map(|(_, e)| e)
}
