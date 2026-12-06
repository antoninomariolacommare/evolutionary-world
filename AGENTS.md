# Saecula — instructions for all coding agents

Saecula is a local, autonomous civilization simulator, not a research-only project. The deliverable is working software the owner can install and use on Windows. The product owner approves scope changes, merges to main and public releases.

## Read before working
- [Product and Alpha acceptance](docs/saecula/PRODUCT.md)
- [Current status and handoff](docs/saecula/STATUS.md)
- [Prioritized backlog](docs/saecula/BACKLOG.md)
- [Binding decisions](docs/saecula/DECISIONS.md)
- [Architecture: actual and target](docs/saecula/ARCHITECTURE.md)
- [Testing and delivery](docs/saecula/TESTING.md)
- [Changelog](docs/saecula/CHANGELOG.md)

Read only the relevant existing technical references linked there. Do not repeat audits unless new evidence makes them necessary. These Saecula instructions supersede inherited upstream development conventions where they conflict; keep the existing technical documentation, license and attribution.

## Operating model
- Start from the latest verified main or the explicitly assigned integration branch; inspect git status, branches, open PRs and existing handoffs. Never discard unknown local changes, overwrite someone else's work or silently start a duplicate task.
- Core owns simulation, native history and its stable interfaces. Desktop owns runtime integration, renderer, desktop and packaging. QA independently reviews changes and tests the actual product. A single integration owner coordinates contracts and merges on the feature/integration branch; the owner alone approves merges to main. Roles are assignments, not a requirement to run multiple agents. With scarce credits, use one implementation agent and a separate review when needed.
- Parallelize only disjoint work after defining the shared contract. Use separate branches/worktrees and build output directories as necessary; coordinate ownership before changing shared types, dependencies, lockfiles, checkpoint formats, APIs or workflows.
- Deliver complete user-visible capabilities; organize work into reversible commits, not a sequence of mandatory approvals. Fix reproducible defects within scope. Reuse existing code. Do not rewrite functioning subsystems or create reports instead of implementing. Escalate only irreversible operations, scope changes, unresolved architectural conflicts or genuine blockers.
- Preserve one authoritative simulation and deterministic checkpoint/RNG/history within the same engine. New incompatible engine => previous world concluded and retained, never silently migrated/resumed. Keep historical facts separate from individual knowledge; the engine must not acquire omniscience through the archive.
- Do not expose user data, credentials, local archives or secrets. No upstream auto-updates, deployments, publication or external runtime dependencies without approval. Local observer APIs must be restricted to the local machine and protected against unauthorized state mutation. Preserve fork CI publishing guards.

## Credit and context discipline
- Before long work, identify the smallest useful end-to-end milestone and the files/contracts it touches. Read targeted files; use deterministic scripts and CI for repeated checks. Avoid duplicating exploration across agents.
- Commit coherent working increments before costly tests or context exhaustion where feasible. If unfinished, use a clearly named WIP commit on the assigned branch (not main), label it honestly and record failing/unrun checks. Do not commit generated binaries, credentials, large saves, caches or private data. Push assigned branch checkpoints when permitted and available; never assume an unpushed local commit exists remotely.
- At each milestone, update STATUS with branch, commit, task IDs, verified commands/results, blockers, next executable action and uncommitted changes if any. Record new approved decisions in DECISIONS, and backlog changes in BACKLOG. Update CHANGELOG for user-facing changes. Keep these records short and factual.
- If interrupted, the next agent reconstructs state from Git and the handoff, checks the actual working tree and resumes. Do not claim a quota reset, background continuation, completed tests or recovered files without evidence.
- Finish with exact commit/PR, build artifact link if available, tested versus untested functionality and remaining blockers. Follow [TESTING.md](docs/saecula/TESTING.md). No automatic main merge or public release.
