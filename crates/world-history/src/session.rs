use crate::{fail, Checkpoint, Result, Store};
use sim_core::{
    history::{observe_all, observe_world},
    sim::{serialize::FramePayload, simulation::Simulation},
};
use std::path::Path;

/// Autonomous headless session. Mutation stays private: unrecorded commands and
/// adaptive memory-pressure interventions cannot slip into a replayable run.
pub struct Session {
    sim: Simulation,
    pub(crate) store: Store,
    seq: u64,
    checkpoint: Option<Checkpoint>,
    poisoned: bool,
}
impl Session {
    pub fn create(dir: &Path, sim: Simulation) -> Result<Self> {
        let origin = if sim.tick_count == 0 {
            "initial_census"
        } else {
            "existing_checkpoint_partial_history"
        };
        let events = observe_world(&sim).map_err(fail)?;
        let mut store = Store::create(dir, sim.tick_count, origin)?;
        store.append_recorded(0, sim.tick_count, &events)?;
        let mut s = Self {
            sim,
            store,
            seq: 0,
            checkpoint: None,
            poisoned: false,
        };
        s.store.record_initial(&s.sim)?;
        s.checkpoint()?;
        Ok(s)
    }
    pub fn resume(dir: &Path) -> Result<Self> {
        Self::resume_store(Store::open(dir)?)
    }
    pub(crate) fn resume_store(store: Store) -> Result<Self> {
        store.ensure_not_concluded()?;
        if store.engine != crate::engine_id() {
            return Err(fail("original engine required for durable tail recovery"));
        }
        let (sim, c) = store.restore_checkpoint()?;
        let (head, head_tick) = store.head()?;
        if head < c.sequence || head_tick < c.tick {
            return Err(fail("archive is behind checkpoint"));
        }
        let mut s = Self {
            sim,
            store,
            seq: c.sequence,
            checkpoint: Some(c),
            poisoned: false,
        };
        // Only autonomous ticks are supported. Every confirmed tail batch is
        // checked, including its payloads; divergence leaves the archive intact.
        while s.seq < head {
            s.step()?;
        }
        if s.sim.tick_count != head_tick {
            return Err(fail("archive tick/sequence mismatch"));
        }
        Ok(s)
    }
    pub(crate) fn into_store(self) -> Store {
        self.store
    }
    pub fn simulation(&self) -> &Simulation {
        &self.sim
    }
    /// Full observer frame. Frame serialization updates only renderer caches,
    /// which are excluded from the authoritative checkpoint and replay.
    pub fn observer_frame(&mut self) -> FramePayload {
        self.sim.state_frame()
    }
    pub fn position(&self) -> u64 {
        self.seq
    }
    pub fn step(&mut self) -> Result<()> {
        if self.poisoned {
            return Err(fail(
                "history session failed; drop and resume from durable storage",
            ));
        }
        self.poisoned = true;
        let next = self
            .seq
            .checked_add(1)
            .ok_or_else(|| fail("operation counter overflow"))?;
        let tick = self
            .sim
            .tick_count
            .checked_add(1)
            .ok_or_else(|| fail("tick counter overflow"))?;
        let (_, events) = observe_all(tick, || self.sim.tick()).map_err(fail)?;
        if self.sim.tick_count != tick {
            return Err(fail("simulation did not advance exactly one tick"));
        }
        self.store.append_recorded(next, tick, &events)?;
        self.seq = next;
        self.poisoned = false;
        Ok(())
    }
    pub fn checkpoint(&mut self) -> Result<Checkpoint> {
        if self.poisoned {
            return Err(fail("cannot save failed history session"));
        }
        self.poisoned = true;
        let c = self.store.publish(&self.sim, self.seq, self.checkpoint.clone())?;
        self.checkpoint = Some(c.clone());
        self.poisoned = false;
        Ok(c)
    }
}
