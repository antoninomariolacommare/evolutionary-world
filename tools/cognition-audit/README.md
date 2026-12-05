# Saecula cognition diagnostics

This independent Cargo package uses the checkout's sim-core through a relative path. Build in release mode. Keep reports, targets and checkpoints outside the source tree.

```bash
export RAYON_NUM_THREADS=2
export CARGO_TARGET_DIR=/tmp/saecula-audit-target
cargo build --manifest-path tools/cognition-audit/Cargo.toml --release --locked --bins
"$CARGO_TARGET_DIR"/release/saecula-cognition-audit > choices.json
for seed in 7 42 101; do "$CARGO_TARGET_DIR"/release/natural "$seed" 6100; done > natural.jsonl
```

For the baseline copy this diagnostic package unchanged into the same relative path of a separate checkout of b1273cb0. Build and save the two binaries separately. The first 18 probes reproduce phase 6A. Probe 19 adds a positive control and 30 favourable outcomes after punishment. Each paired choice experiment supplies exactly the same 4096 seeds. Synthetic values and direct action-handler calls are explicit fixtures.

The Linux natural observer runs one process per seed. The time column sums wall time inside Simulation::tick. RSS is process high-water memory, including the observer. At the 100-age cadence the observer counts a prune when a living person's table goes from more than 120 rows to 80–82 (80 kept plus at most one exact and one general row). This boundary measurement may omit removed individuals. No counters or timing enter the simulation. The output includes all final living row counts, number of action values, cumulative calendar deaths and the histogram of memory kinds. These are short local comparisons, not performance gates.

To repeat the phase 6A static action and optional natural snapshot analysis on existing JSON checkpoints:

```bash
python3 tools/cognition-audit/scan.py /tmp/saecula-scan checkpoint-6100.json checkpoint-60000.json
```
