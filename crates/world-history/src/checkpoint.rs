use crate::{fail, integer, Result, Store};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sim_core::sim::simulation::Simulation;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub file: String,
    pub sequence: u64,
    pub tick: u64,
    pub sha256: String,
    pub batch_digest: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u32,
    world_id: String,
    timeline_id: String,
    engine_id: String,
    current: Checkpoint,
    previous: Option<Checkpoint>,
}

pub(crate) fn hash_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
pub(crate) fn sync_dir(path: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}
fn atomic_json(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    let mut file = File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::rename(tmp, path)?;
    sync_dir(path.parent().unwrap())
}

impl Store {
    fn read_manifest(&self, path: &Path) -> Result<Manifest> {
        if fs::metadata(path)?.len() > 64 * 1024 {
            return Err(fail("manifest exceeds size limit"));
        }
        let m: Manifest = serde_json::from_slice(&fs::read(path)?)?;
        if m.version != 1
            || m.world_id != self.world_id
            || m.timeline_id != self.timeline_id
            || m.engine_id != self.engine
        {
            return Err(fail("incompatible archive manifest identity/version/engine"));
        }
        Ok(m)
    }
    pub(crate) fn validate_checkpoint(&self, c: &Checkpoint) -> Result<()> {
        if c.sha256.len() != 64
            || !c.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            || c.file != format!("checkpoint-{}-{}.json", c.sequence, c.sha256)
        {
            return Err(fail("invalid checkpoint filename"));
        }
        let row: Option<(i64, i64, String, String)> = self
            .conn
            .query_row(
                "SELECT seq,tick,sha256,batch_digest FROM checkpoints WHERE file=?",
                [&c.file],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        if row
            != Some((
                integer(c.sequence)?,
                integer(c.tick)?,
                c.sha256.clone(),
                c.batch_digest.clone(),
            ))
        {
            return Err(fail("checkpoint association missing or inconsistent"));
        }
        let Some((tick, digest, _)) = self.batch(c.sequence)? else {
            return Err(fail("checkpoint batch is missing"));
        };
        if tick != c.tick || digest != c.batch_digest {
            return Err(fail("checkpoint archive position mismatch"));
        }
        if hash_file(&self.dir.join("checkpoints").join(&c.file))? != c.sha256 {
            return Err(fail("checkpoint hash mismatch"));
        }
        Ok(())
    }
    /// Load only a published pair. Prepared but unpublished generations are never promoted implicitly.
    pub(crate) fn restore_checkpoint(&self) -> Result<(Simulation, Checkpoint)> {
        self.select_checkpoint(|c| {
            let bytes = fs::read(self.dir.join("checkpoints").join(&c.file))?;
            let sim = Simulation::from_checkpoint_bytes(0, &bytes).map_err(fail)?;
            if sim.tick_count != c.tick {
                return Err(fail("checkpoint tick mismatch"));
            }
            Ok(sim)
        })
    }

    pub(crate) fn published_checkpoint(&self) -> Result<Checkpoint> {
        self.select_checkpoint(|_| Ok(())).map(|(_, c)| c)
    }

    fn select_checkpoint<T>(&self, load: impl Fn(&Checkpoint) -> Result<T>) -> Result<(T, Checkpoint)> {
        let mut errors = Vec::new();
        for name in ["manifest.json", "manifest.previous.json"] {
            let manifest = match self.read_manifest(&self.dir.join(name)) {
                Ok(m) => m,
                Err(e) => {
                    if e.to_string().starts_with("incompatible archive manifest") {
                        return Err(e);
                    }
                    errors.push(e.to_string());
                    continue;
                }
            };
            for c in std::iter::once(manifest.current).chain(manifest.previous) {
                let candidate = self.validate_checkpoint(&c).and_then(|()| load(&c));
                match candidate {
                    Ok(value) => {
                        if !errors.is_empty() {
                            eprintln!(
                                "history: recovered previous verified checkpoint at tick {} ({})",
                                c.tick,
                                errors.join("; ")
                            );
                        }
                        return Ok((value, c));
                    }
                    Err(e) => errors.push(e.to_string()),
                }
            }
        }
        Err(fail(format!(
            "no valid coordinated checkpoint: {}",
            errors.join("; ")
        )))
    }
    pub(crate) fn publish(
        &mut self,
        sim: &Simulation,
        seq: u64,
        previous: Option<Checkpoint>,
    ) -> Result<Checkpoint> {
        self.ensure_not_concluded()?;
        let Some((tick, batch_digest, _)) = self.batch(seq)? else {
            return Err(fail("cannot checkpoint uncommitted history"));
        };
        if tick != sim.tick_count {
            return Err(fail("checkpoint not at archive boundary"));
        }
        let dir = self.dir.join("checkpoints");
        fs::create_dir_all(&dir)?;
        #[cfg(test)]
        self.trip(crate::tests::Fault::BeforeFile)?;
        let prepared = dir.join("prepared.json");
        sim_core::sim::persistence::write_save_to_disk(
            &sim.to_save_state(),
            prepared
                .to_str()
                .ok_or_else(|| fail("non UTF-8 checkpoint path"))?,
        )?;
        let sha256 = hash_file(&prepared)?;
        let c = Checkpoint {
            file: format!("checkpoint-{seq}-{sha256}.json"),
            sequence: seq,
            tick,
            sha256,
            batch_digest,
        };
        let path = dir.join(&c.file);
        if path.exists() {
            if hash_file(&path)? != c.sha256 {
                return Err(fail("existing checkpoint content conflict"));
            }
            fs::remove_file(prepared)?;
        } else {
            fs::rename(prepared, &path)?;
        }
        sync_dir(&dir)?;
        #[cfg(test)]
        self.trip(crate::tests::Fault::AfterFile)?;
        self.conn.execute(
            "INSERT INTO checkpoints VALUES (?,?,?,?,?) ON CONFLICT(file) DO NOTHING",
            params![c.file, integer(seq)?, integer(tick)?, c.sha256, c.batch_digest],
        )?;
        self.validate_checkpoint(&c)?;
        #[cfg(test)]
        self.trip(crate::tests::Fault::AfterAssociation)?;
        let m = Manifest {
            version: 1,
            world_id: self.world_id.clone(),
            timeline_id: self.timeline_id.clone(),
            engine_id: self.engine.clone(),
            current: c.clone(),
            previous: previous.filter(|p| p != &c),
        };
        let target = self.dir.join("manifest.json");
        // Save a valid older manifest before replacing the public pointer.
        if let Ok(old) = self.read_manifest(&target) {
            if self.validate_checkpoint(&old.current).is_ok() {
                atomic_json(
                    &self.dir.join("manifest.previous.json"),
                    &serde_json::to_vec_pretty(&old)?,
                )?;
            }
        }
        #[cfg(test)]
        self.trip(crate::tests::Fault::BeforeManifest)?;
        atomic_json(&target, &serde_json::to_vec_pretty(&m)?)?;
        #[cfg(test)]
        self.trip(crate::tests::Fault::AfterManifest)?;
        // Keep only files referenced by either published manifest. DB history is never pruned.
        let mut keep = std::collections::BTreeSet::new();
        for name in ["manifest.json", "manifest.previous.json"] {
            if let Ok(m) = self.read_manifest(&self.dir.join(name)) {
                keep.insert(m.current.file);
                if let Some(p) = m.previous {
                    keep.insert(p.file);
                }
            }
        }
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("checkpoint-") && name.ends_with(".json") && !keep.contains(&name) {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(c)
    }
}
