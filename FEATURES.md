# Features

What Ferripak does for players and game makers. Current native behavior is described below; the old Chromium feature records are retained as history, not active requirements.

**Ferripak SDK** is for building cartridges; **Ferripak Core** runs them in RetroArch. **Ferripak Station** is a future kiosk/library UI, not implemented. [0017](memory/adr/0017-ferripak-product-naming.md) defines the names and compatibility boundary.

Raspberry Pi 3 Linux ARM64 is implemented. macOS Apple Silicon has an experimental Vulkan/Metal backend, proven first with Snake 3D FX bytecode. Platform differences belong in a feature's **Parity** section.

## Tags

| Tag | UX surface |
| --- | --- |
| `#play` | Starting, controlling, hearing and leaving a game inside RetroArch |
| `#cartridges` | Making, packing and installing game files |
| `#setup` | Building, installing and checking the engine |

## Inventory

| Feature | Tag | Summary |
| --- | --- | --- |
| [Play native games](memory/features/native-games.md) | `#play` | Run local `.wasm` and `.aot` games with GPU graphics, controls, sound, saves and supported RetroArch options |
| [Built-in games](memory/features/built-in-games.md) | `#play` | Find eight playable entries: seven full games plus the WASM Cube SDK example, with controls, sound and camera notes, and platform limits |
| [Performance snapshot](memory/features/performance.md) | `#setup` | Latest retained frame-rate, startup and memory observations, with workload and platform caveats |
| [Package and install games](DEVELOPMENT.md#make-and-install-a-game) | `#cartridges` | Build Pi bytecode/native packages or experimental Mac bytecode and add games to the Ferripak playlist |
| [Build and install the core](DEVELOPMENT.md#build-and-install-the-core) | `#setup` | Build the Pi or experimental Apple Silicon target from the root workspace |
| [Headless checks](harness/README.md) | `#setup` | Exercise input, pixels, audio, reloads and timing without a display |

### Open questions

- Mac AOT and broader game/frontend parity remain unverified. [0016](memory/adr/0016-macos-apple-silicon-target.md) records the implemented proof and remaining validation gates.
- Browser `.cgx` and WASM-4 comparison games are not Ferripak Core cartridges. Their sources and bundles were removed; the [Chromium archive](memory/chromium-poc.md) retains their measurements, not runnable packages.

## Retired Chromium inventory

The records below describe Cartidgex at `65e3f10` and its [historical measurements](memory/chromium-poc.md). Chromium was removed by [0015](memory/adr/0015-flat-workspace-and-platform-targets.md). Their old limitations and open questions do not describe the native runtime.

| Feature | Tag | Summary |
| --- | --- | --- |
| [Play a cartridge](memory/features/play-cartridge.md) | `#play` | Pick a game in RetroArch and play it with no browser window |
| [Controller input](memory/features/controller-input.md) | `#play` | Move with the D-pad and act with A |
| [Game audio](memory/features/game-audio.md) | `#play` | Hear game sound through RetroArch after the first press |
| [Session lifecycle](memory/features/session-lifecycle.md) | `#play` | Pause, resume, reset, reload and quit cleanly |
| [Cartridge errors](memory/features/cartridge-errors.md) | `#play` | See why a game can't start instead of a blank screen |
| [Game runtime](memory/features/game-runtime.md) | `#cartridges` | What a web game can rely on inside a cartridge |
| [Package a game](memory/features/package-game.md) | `#cartridges` | Turn a game folder into one `.cgx` file |
| [Install games](memory/features/install-games.md) | `#cartridges` | Add games to RetroArch's Cartidgex playlist |
| [Build and install the core](memory/features/build-install-core.md) | `#setup` | Build the engine for a machine and add it to RetroArch |
| [Headless checks](memory/features/headless-checks.md) | `#setup` | Verify games, timing and latency without a display |

### Historical reviewed sources

- `main` at `65e3f10`, dated 2026-11-29.
- Measured on a Raspberry Pi 3 (Debian 13.7, RetroArch 1.20.0). No x86-64 desktop results are recorded yet.
- These pre-publication revision IDs do not identify commits in this repository's fresh history. Treat the records as archived evidence, not checkout instructions.

## Feature file format

Every `memory/features/<feature-name>.md` uses these sections, in order:

1. `# Feature name`
2. One bare backtick tag from the table above, such as `` `#play` ``
3. `## Problem`: what the player or game maker is trying to do
4. `## Solution`: how Ferripak helps, starting with the visible entry point
5. `## Touchpoints`: related features and source evidence
6. `## Rules`: a fenced `text` tree of UX invariants, grouped by action or state
7. `## Parity`: supported and planned platform differences, or "No known differences."
8. `## FAQ`: 3-5 common questions with short answers
9. `## Acceptance criteria`: observable prose scenarios, not test names or code

## Documentation principles

- Describe one coherent capability per file. Use a stable kebab-case filename.
- Explain workflows and outcomes, not classes or algorithms. Keep durable implementation rationale in [ADR.md](ADR.md).
- Choose one primary tag. Link related features instead of repeating their rules.
- State shared behavior once. Put machine-specific rules in Parity, including a missing capability.
- Keep Rules durable. Include persistence, gates and failure behavior when they affect the user. Trees group outcomes, not call paths.
- Keep Acceptance criteria observable. They describe how a person recognizes the behavior in use, independently of how it is tested.
- Use short sentences and UX-first language. Don't use em dashes or break lines mid-sentence.
- Describe behavior the current source supports. Label assumptions and unresolved questions, and don't promote a plan or experiment into a working feature.
- Name source files and functions, pinned to the reviewed revision.

## Before changing behavior

1. Find the affected features in the inventory and read their files.
2. Treat each Rule as a requirement. Confirm intentional changes to those rules with the user before updating them.
3. Read the relevant records in [ADR.md](ADR.md).
4. Check Parity. A change on one machine must not silently rewrite the documented behavior of the other.

## After changing behavior

- Update Solution, Touchpoints, Rules, Parity, FAQ and Acceptance criteria in the same change as the behavior.
- Add a new feature file and inventory row together. Remove both when a capability disappears.
- If only one machine gains or loses a capability, update Parity rather than creating a duplicate record.
- Add an observable scenario for each new rule. Disclose missing validation in the commit message, not as a checklist in the feature file.
- Record new durable implementation decisions through [ADR.md](ADR.md).
- Keep the inventory, open questions and related-feature links current.
- Update the performance snapshot only from recorded measurements, retaining the hardware, workload, date or missing-date caveat, source and metric definitions. Historical results stay with their original evidence; they are not performance guarantees.

## Feature template

Copy this structure into `memory/features/<feature-name>.md`. Use only branches supported by the feature's actual behavior.

````markdown
# Feature name

`#existing-tag`

## Problem
What people want to do and what gets in their way.

## Solution
How they do it, including the main entry point.

## Touchpoints
- [Related feature](related-feature.md): where people arrive or continue.
- Source: files and functions at the reviewed revision.

## Rules
```text
Action
├─ Condition met → expected outcome
└─ Condition not met → expected alternative
```

## Parity
No known differences.

If differences exist, describe them for each platform. Label planned or unverified platforms instead of assuming parity.

## FAQ
- **Common question?** A short answer.
- **Second question?** A short answer.
- **Third question?** A short answer.

## Acceptance criteria
- From the entry point, people can perform the action and see its result.
- When the relevant failure occurs, people see the supported outcome.
````

## Testing philosophy

Acceptance criteria describe expected UX, not proof that it is currently tested. Checks should protect those outcomes without freezing implementation details. Keep test names and pass/fail reports out of feature files; commands live in [DEVELOPMENT](DEVELOPMENT.md#headless-harness). Performance observations belong in the [snapshot](memory/features/performance.md), separate from acceptance criteria. Historical Chromium results remain in the [POC archive](memory/chromium-poc.md#reproduce-the-checks).
