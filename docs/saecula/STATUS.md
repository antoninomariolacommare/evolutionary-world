# Current status / handoff

Updated 2026-12-06. Alpha starts from `8a96617d0fb833ecd62dc6ca603d28643f44545a` (merged PR6). Local `main` and `origin/main` matched when the branch was created. No open PRs or other worktrees were present at setup.

## What is done
- PR1: deterministic full checkpoints and fork CI safeguards.
- PR2: native permanent vital history and genealogies.
- PR3: world lifecycle and permanent conclusion.
- PR4: permanent social/community history.
- PR5: memory identity/valence dedup and symmetric deterministic Q pruning. Motor CI [47551898150](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47551898150) passed; final docs CI [47632014325](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47632014325) passed. 1,227 Rust tests passed / 2 ignored according to [validation](../validation/cognition/6B1.md). Windows product not verified.
- Post-merge pipeline [47632558629](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47632558629) completed successfully, verified after the workflow documents were prepared. Cache-cleanup run [47632558515](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47632558515) reported startup_failure; inspect if relevant, not evidence of a motor failure. Recheck live results before implementation.

## What is not done
The opt-in runtime can create and resume one archive, serve an authenticated observer API and checkpoint on suspend. Electron still defaults to the inherited simulation. The Saecula world catalog, integrated historical UI, engine update workflow, Windows packaging and Alpha QA remain open. See [BACKLOG](BACKLOG.md) for all acceptance-critical work.

## Next action
Carry the local API into Electron through narrowly scoped IPC. Keep the bearer token in the main process. Reuse the renderer's binary frame decoder and keep the inherited mode isolated while the Alpha catalog is built. Extend the archive API with paginated person, genealogy and social queries, then test a disposable world through the Electron process and renderer.

## Active work register
| Item | Evidence |
|---|---|
| Task and branch | A01/A04 groundwork and Windows development setup on `codex/saecula-alpha`, in the primary `Saecula Progetto` checkout. Git commits are local. |
| Baseline CI | [Run 47641773997](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47641773997) passed native/WASM parity and the frontend build. Rust lint, test shards, performance gates and desktop typecheck were skipped on that run. Publication jobs were skipped. The two WASM packages supplied the renderer build. |
| Windows toolchain | Git 2.56.1, Rust/Cargo 1.100.1 with MSVC x64, Visual Studio 2022 Build Tools 17.14.45 and Windows SDK 10.0.26100.0, Node 24.22.3 and pnpm 11.25.0 on user PATH. |
| Desktop fixes | `3e109efa` makes the build portable across shells. `184199b0` corrects Windows file flushing during staged save migration and makes its tests runnable on an ordinary Windows account. |
| Build and startup | `cargo build --release --locked --bin simulation-rs --bin headless` succeeded. Headless seed 42 completed five ticks with 120 living inhabitants. `pnpm --dir apps/desktop run build` succeeded. Electron 45.2.3 opened the existing map (1384×697 canvas) with the native server returning HTTP 200 on `/health`, using an isolated data directory. |
| Automated checks | Electron main suite had 221 passes and one macOS-only skip. `cargo test --release --locked -p world-history --lib` passed all 30 checks. Rust format check passed with `--config newline_style=Auto` for the Windows checkout. |
| Archive smoke | The Windows process smoke passed with engine `6d3ad889d5fa45c1116cae23fe063bb7c91aa7d71c9714e3d7ded199240bdbd4:parallel`. It checked a frame, census pagination, mutation without credentials, duplicate writer refusal, pause, speed, suspension at tick 21, resumed identity and permanent conclusion at tick 28 with readable history. The first run exposed a Windows lock error mapping and the retry included the fix. |
| Local outputs | `target/release/simulation-rs.exe`, `target/release/headless.exe` and `apps/desktop/dist`. Smoke uses disposable worlds. Keep generated files out of commits. |
| Outstanding evidence | Full workspace Clippy and tests, native renderer integration, interruption and incompatible-build UI drills, long-duration measures, packaging and independent QA. |

If stopped by quota or context, resume by reading AGENTS, this entry, git status/log/diff and PR checks. A local-only commit is recoverable only from that local repository; do not claim remote persistence until push is confirmed. Never reset or clean a dirty worktree blindly. If an interruption prevents recording a handoff, inspect actual state before continuing.
