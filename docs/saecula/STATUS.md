# Current status / handoff

Updated 2026-12-06. Baseline: main commit `e45772d3092ce898984c6f72ddfcd8c4ed7ea5f9` (merged PR5). This is a snapshot, not a substitute for checking Git and current CI.

## What is done
- PR1: deterministic full checkpoints and fork CI safeguards.
- PR2: native permanent vital history and genealogies.
- PR3: world lifecycle and permanent conclusion.
- PR4: permanent social/community history.
- PR5: memory identity/valence dedup and symmetric deterministic Q pruning. Motor CI [47551898150](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47551898150) passed; final docs CI [47632014325](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47632014325) passed. 1,227 Rust tests passed / 2 ignored according to [validation](../validation/cognition/6B1.md). Windows product not verified.
- Post-merge pipeline [47632558629](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47632558629) completed successfully, verified after the workflow documents were prepared. Cache-cleanup run [47632558515](https://github.com/antoninomariolacommare/evolutionary-world/actions/runs/47632558515) reported startup_failure; inspect if relevant, not evidence of a motor failure. Recheck live results before implementation.

## What is not done
No accepted Saecula Windows Alpha, no integrated native observer/archive, no automatic safe incompatible-engine update workflow, no verified long-duration Windows run. The existing browser/desktop source is upstream-derived; do not describe it as an integrated Saecula build. Known residual cognition issues tracked in BACKLOG.

## Next action
After the workflow documents are merged, start the Alpha integration from latest main. Verify actual post-merge CI. Inspect local worktrees and existing remote branches before editing. Assign A01 to Core/implementation lead; define one authoritative native runtime and shared contract with Desktop; immediately aim for a runnable Windows vertical slice covering A02/A03/A05, with A04 and A06 required for Alpha acceptance. No repeat audit. If credits are limited, one agent may own the vertical slice and a later independent QA session reviews it. No main merge or public release without owner approval.

## Active work register
No Alpha assignment or code branch created by this documentation setup. Unknown local worktrees must be checked by the next coding agent.

Update this section at each meaningful checkpoint, not after every message. For concurrent assignments append one short entry per branch; the integration owner reconciles after integration.

```text
Updated UTC:
Task ID / owner:
Base / branch / worktree:
Last committed SHA / remote pushed?:
What works (evidence):
Changed interface / files:
Uncommitted work (if any, exact paths):
Checks passed (command + result/log):
Checks failing or not run:
Artifact / PR (if available):
Blocker / decision needed:
Next concrete command or action:
```

If stopped by quota or context, resume by reading AGENTS, this entry, git status/log/diff and PR checks. A local-only commit is recoverable only from that local repository; do not claim remote persistence until push is confirmed. Never reset or clean a dirty worktree blindly. If an interruption prevents recording a handoff, inspect actual state before continuing.
