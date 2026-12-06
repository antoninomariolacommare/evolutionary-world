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
The Saecula observer opens through `dev:archive` and attaches to one separately launched world. It shows the live map, census, recorded parent and child links, and available vital and social events. The world catalog, community history UI, engine update workflow, Windows packaging and Alpha acceptance remain open. See [BACKLOG](BACKLOG.md) for all acceptance-critical work.

## Next action
Connect a desktop catalog to the runtime so a user can select, create and reopen named worlds. Add community history to the observer and verify a historical individual whose runtime state has been removed. Preserve the current IPC and writer boundaries.

## Active work register
| Item | Evidence |
|---|---|
| Task and branch | A01–A04 development on `codex/saecula-alpha`, in the primary `Saecula Progetto` checkout. Native runtime checkpoint `5a0cebb5`, Electron observer checkpoint `3fcf0639`. Git commits are local. |
| Baseline CI | [Run 47641773997](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47641773997) passed native/WASM parity and the frontend build. Rust lint, test shards, performance gates and desktop typecheck were skipped on that run. Publication jobs were skipped. The two WASM packages supplied the renderer build. |
| Windows toolchain | Git 2.56.1, Rust/Cargo 1.100.1 with MSVC x64 and the `wasm32-unknown-unknown` target, Visual Studio 2022 Build Tools 17.14.45 and Windows SDK 10.0.26100.0, Node 24.22.3 and pnpm 11.25.0 on user PATH. |
| Desktop fixes | `3e109efa` makes the build portable across shells. `184199b0` corrects Windows file flushing during staged save migration and makes its tests runnable on an ordinary Windows account. |
| Build and startup | `cargo build --release --locked --bin simulation-rs --bin headless` succeeded. Headless seed 42 completed five ticks with 120 living inhabitants. `pnpm --dir apps/desktop run build` succeeded. Electron 45.2.3 opened the existing map (1384×697 canvas) with the native server returning HTTP 200 on `/health`, using an isolated data directory. |
| Automated checks | Electron main suite had 221 passes and one macOS-only skip. `cargo test --release --locked -p world-history --lib` passed all 30 checks. Workspace Clippy passed with `-D warnings` in Release. Rust format check passed with `--config newline_style=Auto` for the Windows checkout. ESLint passed on the changed renderer files. |
| Archive smoke | The Windows process smoke passed with engine `6d3ad889d5fa45c1116cae23fe063bb7c91aa7d71c9714e3d7ded199240bdbd4:parallel`. It checked a frame, census pagination, mutation without credentials, duplicate writer refusal, pause, speed, suspension at tick 21, resumed identity and permanent conclusion at tick 28 with readable history. The first run exposed a Windows lock error mapping and the retry included the fix. |
| Saecula observer smoke | Windows Electron displayed the native map and paged the census. The UI paused and continued the same session, the native tick advanced with the observer closed, a reopened observer suspended the world, and a fresh observer read the concluded census without a writer. Renderer requests used IPC. The native smoke also verified authorized stop and process exit. |
| Individual archive smoke | The Windows native smoke read a founder's first observation, empty recorded genealogy, vital and social pages, returned `null` for an unknown ID and rejected an incomplete cursor. Electron opened the corresponding person view and displayed its historical event in active and concluded worlds. |
| Local outputs | `target/release/simulation-rs.exe`, `target/release/headless.exe` and `apps/desktop/dist`. Smoke uses disposable worlds. Keep generated files out of commits. |
| Outstanding evidence | Full workspace tests, community and catalog integration, interruption and incompatible-build UI drills, long-duration measures, packaging and independent QA. |

If stopped by quota or context, resume by reading AGENTS, this entry, git status/log/diff and PR checks. A local-only commit is recoverable only from that local repository; do not claim remote persistence until push is confirmed. Never reset or clean a dirty worktree blindly. If an interruption prevents recording a handoff, inspect actual state before continuing.
