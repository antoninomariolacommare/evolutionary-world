# Saecula changelog

No accepted Alpha or 1.0 release yet. This records merged product changes and keeps upstream version numbers distinct from Saecula releases. Add dated entries with PR/commit when merged; do not list planned features as shipped.

## QA branch · 2026-12-07 · pending integration

The catalog now checks world identity before opening, resuming or permanently concluding a world. If another archive has replaced it, restore the original directory. Verify older linked directories before first use because older catalog entries stored only the seed for identification. See [MSI QA](QA-MSI.md).

## Windows Alpha review candidate · 2026-12-07

- The Windows x64 package opens the catalog directly. Its MSI smoke exercises separate named worlds, background execution, suspension, portable relocation, resume and permanent conclusion.
- MSI archive checks cover a naturally extinct community and a dead person removed from the live simulation. The incompatible-engine drill confirms that a durable tail is preserved until the verified original executable can recover it.

## Local Alpha development branch · 2026-12-06

- The existing Electron app builds from PowerShell and flushes staged world files correctly on Windows.
- The opt-in Saecula native runtime can create, observe, pause, suspend and resume an archived world. It can read the census after permanent conclusion.
- The Saecula development observer displays the native map and historical census in Electron. The native process can keep advancing after the window closes, and the observer can attach to a concluded archive in read-only mode.
- Individual archive records show the first observation, recorded parent and child links, vital events and available social events. They remain accessible in concluded worlds.
- The local Windows x64 development ZIP includes the native runtime, Electron observer, preview guide and upstream notices.
- The desktop catalog creates, opens, suspends, resumes and concludes named worlds. The observer distinguishes live needs, memories and relations from archived observations, and includes community timelines and conflict filtering.
- Saecula retains the executables used to create its managed worlds and blocks incompatible resume. Conclusion can recover a durable tail with a verified original executable. An update that cannot safely conclude a world leaves its archive in place and shows an error.
- The catalog can reference an existing archive selected in the Windows folder chooser. Its original location and provenance are preserved.

## Unreleased — foundation
- PR #1: deterministic checkpoint v8, full RNG/runtime continuity and inherited fork CI publishing safeguards.
- PR #2: permanent native historical archive and genealogy, durable writer/checkpoints and headless queries.
- PR #3: explicit world lifecycle and immutable conclusion, exact-engine recovery.
- PR #4: structured social/community history with participant and community queries.
- PR #5: preserve distinct attributed/emotional memories and retain significant positive/negative learned action values through pruning.
- Product status: these features are available in the engine/headless path as documented; desktop integration and Windows delivery are outstanding.

Next deliverable: a running Saecula Alpha build. See PRODUCT and BACKLOG.
