# SAECULA — Product contract

**An Emergent Civilization Simulator**  
*Worlds evolve. Civilizations emerge. History remains.*

## Vision
A local, persistent, autonomous artificial world whose individuals and societies develop through environmental conditions, personal experience and interaction. The user is principally an observer, able to follow a life or society and reconstruct its history long after it disappears. The goal is compelling emergent behavior, not a claim of human consciousness or a scientifically validated human society model. No LLM per individual or paid runtime service.

Target: the owner's Windows MSI computer. Reuse the existing Rust engine, native server, React/WebGL renderer and Electron app. Treat performance and usability as product requirements.

## Alpha — working vertical slice (next delivery)
A downloadable Windows executable or installer, preferably portable if practical. A new user must be able to:
1. Launch Saecula offline, create a named independent world with a seed and clear engine identity, and see a live map.
2. Observe individuals and communities, control speed, pause, and inspect current personality, needs, memories and relations. The native process can keep evolving while the observer window is closed, provided the machine and process remain running; provide explicit controls to suspend/stop.
3. Browse retained history, genealogy, social/community events and biographies of dead individuals even after RAM removal. Make unavailable/partial history explicit. Do not pretend selective events constitute a complete biography or provide invented facts.
4. Suspend safely, reopen/resume the same compatible world, recover from interruption, conclude a world permanently and read its history afterward. Separate active, suspended and concluded worlds. Do not create two writers for one world.
5. Keep old world archives readable. Before an incompatible motor update, safely close the old world using the compatible engine if recovery is needed. Never silently reopen under new rules, erase history or relabel engine provenance. If safe closure is impossible, block the incompatible transition and explain the recovery path.
6. Use the Saecula identity and local storage independently of upstream update/deployment services. Keep upstream MIT notices and credit. No public release without owner approval.

Required Alpha scope: the vertical slice above, integration of PRs 1–5, and fixes for blocking correctness/usability/security defects. Remaining cognitive improvements are pursued alongside integration when bounded and validated; do not make first runnable delivery contingent on a total cognitive redesign. If a must-have is missing, label the build a development preview, not accepted Alpha.

## Playable product acceptance

The merged PR #7 is a technical foundation, not accepted gameplay. Restore usable observation and interaction instead of reducing the original experience. The user must be able to switch thematic maps, compare societies and resources, inspect people and trends, and intervene when desired. Map layers must reflect actual data; political claims, faith, language, ancestry and culture are distinct. Improve generated in-world naming without changing stable IDs. Retain historical coverage and mark missing observations rather than fabricating boundaries or indicators.

Keep autonomous observation as the default. G01 is now a priority for the next playable build: reuse The Human Box intervention tools only when the user opts in. Archive every applied intervention separately identifiable from autonomous events, with enough ordered input to replay it deterministically in the same engine.

## Beta — distinctive simulation and observer experience
Develop autobiographical memory, individual differences shaped by experience, learning and social transmission rather than inheritance of acquired state, meaningful trust/reputation/emotions, cultural diversity and less predetermined institutional trajectories. Improve map and history browsing (individuals, genealogy, communities, timeline, statistics and atlas), guided by real usage and verified mechanisms. Preserve useful existing rules; change them where they constrain the product. Not every suggested feature is already implemented.

## 1.0 — reliable local product
Autonomous long-duration operation, safe world/version management, responsive observation on the target MSI, repeatable installation/update/recovery, polished interface and documentation. Verify sustained resource usage and representative worlds. Set measurable long-run targets from actual hardware baselines rather than inventing performance guarantees.

## Non-goals
No rewrite of the entire engine or renderer without compelling evidence; no mandatory online backend; no fabricated past; no deterministic storyline imposed by narrative scripts; no public distribution, telemetry, upstream services or irreversible archive changes by default.
