# Binding decisions

These are the product constraints carried forward from the project. Implementation choices may change with evidence, but do not silently reverse the product constraints. New decisions: record date, status, reason, alternatives and impact; proposals are not approvals.

| ID | Status | Decision |
|---|---|---|
| D01 | Approved | Name Saecula; An Emergent Civilization Simulator; Worlds evolve. Civilizations emerge. History remains. |
| D02 | Approved | Observer-first autonomous civilization simulation, local Windows/MSI target. Keep the existing functioning Rust/React/WebGL/Electron foundations; no rewrite by default. |
| D03 | Approved | Objective historical facts, subjective individual knowledge and authoritative checkpoint are distinct. History survives deaths and community disappearance. No invented earlier history or archive omniscience. |
| D04 | Approved | An engine update ends the previous world; retain its archive and create a new independent world. In practice compatibility is determined conservatively by the engine identity; observer-only changes that do not alter engine identity may preserve a world. No engine migration or relabeling. |
| D05 | Approved | Preserve deterministic checkpoint/RNG and event continuity within the exact compatible engine. Behavioral corrections may legitimately change trajectories between versions. |
| D06 | Approved | Product-driven Alpha → Beta → 1.0. No mandatory sequence of isolated audits or micro-phases. Deliver running software early; keep tests proportional and evidence-based. |
| D07 | Approved | Owner merges main and authorizes public distribution. Retain attribution and MIT license; keep upstream release/deployment guards. |
| D08 | Operational | Git is the durable source of truth; task handoffs and test evidence go in tracked files and commits. Roles Core/Desktop/QA are coordinated and need not be concurrent. |
| D09 | Operational | Alpha integration before perfection. Do not enable unsupported world-altering commands or hardware-dependent state changes that break deterministic archival replay. |
| D10 | Operational | Credit-aware workflow: save checkpoints of work, reuse CI and harnesses, target context, separate review when useful. No autonomous public release or background-work guarantee. |
| D11 | Approved 2026-12-07 | G01 follows Alpha acceptance at P1. Reuse The Human Box tools in optional God mode. Preserve autonomous operation by default. Unrecorded edits would break D05, so archive interventions with distinct provenance, tick, ordering and replay inputs. No Alpha intervention controls. |

D12 (approved by owner 2026-12-08; product review 2026-12-07): PR #7 is the technical baseline, not accepted gameplay. Prioritize a playable atlas, meaningful world indicators, better generated in-world names and optional God mode. This revises the timing in D11, not its integrity requirements. No product-name change is authorized.

D13 (approved 2026-12-08): The eight product pillars and observable outcomes in PRODUCT govern development. One next playable Alpha based on PR #8, integrating atlas/indicators, coherent naming, and optional God mode with the existing historical foundation. Use only already available credits; no additional purchases or upgrades, broad audits or rewrites. Owner evaluates actual MSI gameplay before further substantial investment. If resources are exhausted, preserve progress and stop. This supersedes conflicting Alpha timing and execution-order guidance, not historical integrity or release authorization.

D14 (owner direction, 2026-12-08): Remove detailed per-inhabitant simulation as a product requirement. Civilization-scale dynamics are the priority; selective historical figures may be retained when supported. Operational consequence: suspend D13 implementation pending bounded standalone comparison of histsim and Kindling against the existing baseline. The engine is not yet selected; preserve all existing code and archives. D02's previous engine preference is subject to this evaluation, not an authorization to replace it. D03–D05, D07 and the no-extra-spend constraint remain in force.

D08–D10 are implementation/management choices adopted to operationalize the approved direction, not independent product features. See PRODUCT, AGENTS and TESTING for their contracts.
