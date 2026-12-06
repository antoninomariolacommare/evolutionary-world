# Backlog — one product, prioritized work

Use stable IDs in commits/handoffs. P0 = acceptance-critical; P1 = high priority, do not block first runnable preview unless it causes a P0 failure; P2 = Beta/1.0. Track actual status here, not in multiple competing task lists. A task may include several related fixes. No artificial approval phases.

| ID | Priority | Owner | Deliverable / acceptance | State |
|---|---|---|---|---|
| A01 | P0 | Core + Desktop | Native runtime integrates world-history Session, single authority, contract for frames, lifecycle, history and errors; local process can run independently of observer; no conflicting save writers | Preview path implemented and tested on Windows. The desktop catalog must still own runtime launch and recovery. |
| A02 | P0 | Desktop | World catalog, create, live map/speed/pause, suspend/resume, conclude and read old/concluded archives; explicit world identity and compatibility | In progress. Attached desktop displays the map and controls one selected world. Catalog and lifecycle selection remain open. |
| A03 | P0 | Desktop + Core | Paginated individual, genealogy, relationship, community and historical queries wired to UI; deceased persons remain accessible; partial/absent history labeled | In progress. The observer reads person records, parent links, child pages and vital/social event pages from the archive, including after conclusion. Community browsing and desktop verification of removed people remain open. |
| A04 | P0 | Core + Desktop | Deterministic runtime and recovery, writer exclusion, no unrecorded commands or hardware-driven trimming, safe incompatible-engine closure/update refusal, protected local API | In progress. Local archive controls, writer exclusion and process crash recovery verified on Windows. The desktop engine update flow remains open. |
| A05 | P0 | Desktop | Saecula identity, local paths and upstream-service independence; Windows binary/installer build artifact through a fork-specific CI path, no public publishing | In progress. Local Windows x64 ZIP built and launched. The fork artifact-only CI path remains open. |
| A06 | P0 | QA | Independent code review, actual process/UI lifecycle smoke tests and failure recovery, Windows artifact test or clear MSI handoff if unavailable | In progress. Windows native and Electron process smoke passed. Independent QA and the full Alpha scenario matrix remain open. |
| C01 | P1 | Core | Autobiographical memory: reduce generic memory dominance, fix unattributed duplicate crowding without merging different people, preserve meaningful recall and bounded storage | Open |
| C02 | P1 | Core | Separate biological predispositions from inherited acquired Q values/knowledge/attitudes; retain real teaching and observation, verify developmental consequences | Open |
| C03 | P1 | Core + QA | Honest decision/learning statistics and meaningful effects of selected high-impact actions; no claim based only on action names or presence of Q rows | Open |
| C04 | P1 | Core | Bound cognitive budgets deterministically; ensure memory pressure does not arbitrarily change cognition in archived runtime (A04 gates integration), investigate remaining growth/legacy queues | Open |
| B01 | P2 | Core + QA | Experience-driven personality/relationships, knowledge transfer, social/cultural diversity, institutions not solely threshold scripts; compare actual behavior, no artificial storyline | Open |
| B02 | P2 | Desktop | Better timelines, family trees, society/atlas/statistics navigation, search and accessibility; prioritize use feedback | Open |
| R01 | P2 | QA + Core | Multi-world, long-duration stability, resource/disk/performance baseline and limits on actual MSI, recovery and update drills | Open |
| R02 | P2 | Desktop + QA | Polish installation, versioned updates, archive retention/backup instructions, user documentation and 1.0 release candidate | Open |

## Execution order (not a phase gate)
Start A01 and prove a minimal end-to-end path A02/A03/A05 as early as possible. Define shared contract first; Desktop can then build against fixtures while Core integrates runtime. Keep A04 mandatory for accepting a world-history build. QA begins reviewing interfaces early and completes A06 on integrated artifact. Run cognitive fixes in a separate coordinated branch or sequentially if credit-limited; integrate them before final Alpha when safe, but do not delay the first runnable preview for all P1/P2 work. Unresolved P0 means preview only.

Known evidence: PR5 fixed dedup of attributed memories and negative Q retention; generic memories, acquired-state inheritance and other cognitive issues remain. See [6A](../validation/cognition/Rapporto-6A.md) and [6B.1](../validation/cognition/6B1.md). Do not reopen fixed defects without evidence.
