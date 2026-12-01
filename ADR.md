# Architecture decision records

This is the inventory and documentation guide for Ferripak and the retired Cartidgex Chromium POC. The records live in [`memory/adr/`](memory/adr/).

ADRs explain **why** the core is shaped the way it is. Each decision is recorded once. Platform differences belong in the record's `## Parity` section.

Current scope: `runtime/`, `sdk/`, `raylib/`, `scripts/`, `harness/` and `games/`. Raspberry Pi 3 Linux ARM64 is implemented; macOS Apple Silicon has an experimental Vulkan/Metal backend. Records 0001-0012 describe the removed Chromium implementation; their original rationale is preserved, not current setup guidance.

Records 0013-0016 retain Rustro-era names in their original rationale and evidence. [0017](memory/adr/0017-ferripak-product-naming.md) defines current Ferripak naming and compatibility.

## Inventory

Numbered by the order the decision first appeared. In the original development history, the first commit was `65e3f10` on 2026-11-29; earlier dates are month-level only. Pre-publication revision IDs in these records may not resolve in this repository's fresh Git history.

| ADR | Decision | Since |
| --- | --- | --- |
| [0001](memory/adr/0001-pinned-prebuilt-cef.md) | Build against a pinned prebuilt CEF | 2026-11 |
| [0002](memory/adr/0002-chromium-helper-process.md) | Run Chromium in a helper process beside the core | 2026-11 |
| [0003](memory/adr/0003-shared-memory-channel.md) | Share frames, input and audio through one memory channel | 2026-11 |
| [0004](memory/adr/0004-private-game-origin.md) | Serve each game from a private https origin | 2026-11 |
| [0005](memory/adr/0005-keep-chromium-sandbox.md) | Keep the Chromium sandbox on | 2026-11 |
| [0006](memory/adr/0006-retropad-as-keyboard.md) | Map the RetroPad to keyboard events | 2026-11 |
| [0007](memory/adr/0007-audio-through-retroarch.md) | Play browser audio only through RetroArch | 2026-11 |
| [0008](memory/adr/0008-software-rendering-headless.md) | Render in software, without a display server | 2026-11 |
| [0009](memory/adr/0009-cgx-cartridges.md) | Package games as `.cgx` cartridges read in place | 2026-11 |
| [0010](memory/adr/0010-separate-engine-and-games.md) | Install the engine once and games separately | 2026-11 |
| [0011](memory/adr/0011-browser-frames-per-tick.md) | Drive browser frames from the RetroArch tick | 2026-11 |
| [0012](memory/adr/0012-keep-audio-capture-on.md) | Keep CEF audio capture on with an inaudible offset | 2026-11 |
| [0013](memory/adr/0013-rustro-native-wasm-core.md) | Run WebAssembly games natively with Rustro | 2026-11 |
| [0014](memory/adr/0014-raylib-in-wasm-for-rustro-games.md) | Draw Rustro games with raylib compiled into the wasm | 2026-11 |
| [0015](memory/adr/0015-flat-workspace-and-platform-targets.md) | Retire Chromium, flatten the native workspace and separate platform setup | 2026-12 |
| [0016](memory/adr/0016-macos-apple-silicon-target.md) | Add macOS Apple Silicon through Vulkan/Metal while sharing games and the runtime | 2026-12 |
| [0017](memory/adr/0017-ferripak-product-naming.md) | Name the platform Ferripak, with SDK, Core and future Station components | 2026-12 |

## Historical evidence

| Record | Purpose |
| --- | --- |
| [Chromium POC archive](memory/chromium-poc.md) | Original browser architecture, experiments, Pi measurements and retired reproduction commands behind ADRs 0001-0012 |
| [Native runtime milestones](memory/adr/0013-rustro-native-wasm-core.md) | Browser-to-native rationale and early runtime, graphics and SDK evidence |
| [raylib measurements](memory/adr/0014-raylib-in-wasm-for-rustro-games.md#measurements) | Renderer trade-offs, including the retired reference Snake games |
| [Mac proof and Ultra/4K follow-up](memory/adr/0016-macos-apple-silicon-target.md#initial-proof) | Vulkan/Metal evidence, hardware, measurements and remaining parity gates |

The [performance feature](memory/features/performance.md) collects the latest retained snapshot; these records preserve the earlier evidence and decisions. Current operating instructions live in [DEVELOPMENT.md](DEVELOPMENT.md), not in archived commands.

## Documentation principles

- Record decisions with lasting constraints or meaningful tradeoffs. Skip routine code changes and implementation details.
- One decision per record, named `memory/adr/NNNN-short-decision.md`. Use the next free number. Keep existing numbers stable.
- One record per decision, never one per platform. Describe platform differences in `## Parity`.
- State the context, the chosen approach and why. Explain real alternatives found in history or experiments. Don't invent rejected options.
- Base claims on code, docs, commits or recorded measurements. Cite files and functions, and commit hashes for dates once they exist. Mark anything inferred as an **Assumption**.
- Accepted records describe what is in the source today. Use Proposed for undecided approaches.
- Cover both benefits and costs under Consequences, including constraints future changes must keep.
- Link related ADRs and feature docs. Don't duplicate feature acceptance criteria or setup commands.
- Add each record to this inventory in the same change. When a decision is replaced, keep its rationale, mark it Superseded and link the replacement. The replacement links back.

## ADR template

Copy this into `memory/adr/NNNN-short-decision.md`. Status is Proposed, Accepted or Superseded. Omit Rejected alternatives when none were considered.

```markdown
# Decision title

**Status:** Proposed

## Context
The problem, constraints and evidence that make this decision necessary.
Link related features and decisions.

## Decision
The chosen approach, why it fits and its scope.

## Rejected alternatives
- Alternative: why it was not chosen and its tradeoffs.

## Consequences
- User or engineering benefit.
- Cost, limitation or risk.
- Constraint future changes must keep.

## Parity
How the x86-64 desktop and the Raspberry Pi diverge on this decision.
Write "No known divergence." when both match.
```
