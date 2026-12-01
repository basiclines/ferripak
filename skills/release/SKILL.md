---
name: release
description: Prepare or publish Ferripak Core binaries for Raspberry Pi 3 Linux ARM64 and experimental macOS Apple Silicon on GitHub Releases. Use /release for version preparation, reviewed release notes, native builds, checksummed archives and verified publishing.
---

# Ferripak Core release

Distribute the core, not games, the SDK, RetroArch or the unimplemented Ferripak Station. Read `DEVELOPMENT.md`, `FEATURES.md` and the relevant platform ADRs before proceeding. Follow the local, human-gated approach in the [Trace release skill](https://github.com/fundure-ventures/trace/blob/main/.github/skills/trace-release/SKILL.md), adapted to Ferripak's two native targets.

Authoring or editing this skill does not authorize a release. A preparation request stops before publishing. Never launch visible RetroArch, change security settings or invent signing/notarization credentials.

## 1. Establish the version and source

Use `gh` with `--repo basiclines/ferripak` for all GitHub operations.

1. Fetch `origin main --tags`. List all GitHub Releases with pagination, including drafts and prereleases, and inspect existing tags.
2. Derive the first release version from `[package].version` in `runtime/Cargo.toml`. For later releases, increment the highest published `vMAJOR.MINOR.PATCH` version's patch component, unless the user explicitly selected another unused, newer semantic version. Stop on ambiguous or non-versioned published history rather than guessing.
3. Use tag `v$VERSION` and title `Ferripak Core $VERSION`. Report the version and its source. Do not copy Trace's app build-number scheme.
4. Require the core package version and its root `Cargo.lock` entry to match `VERSION`, since `retro_get_system_info` exposes Cargo's package version. If a bump is needed, prepare a focused commit on a working branch, updating the lockfile with Cargo. Do not bump SDK, raylib, games or compatibility API versions. Stop until that change is merged; do not build a release from the preparation branch.
5. Before any release build, require a dedicated checkout on branch `main`, a clean index and working tree including untracked files, and `HEAD` equal to freshly fetched `origin/main`. Record its full SHA as `RELEASE_SHA`. Both build hosts must meet these conditions and use that exact SHA.
6. Require the proposed tag to be absent locally, on origin and in GitHub Releases, including drafts. Distinguish an API/network failure from absence.

Do not switch branches, stash, reset, merge or pull to satisfy these gates. Explain any mismatch and stop. A worktree session on a feature branch can prepare a release, but cannot publish from that branch.

## 2. Review release notes and the build plan

Read merged changes since the preceding published version's resolved commit, or the available history for the first release. Write concise, user-facing notes with highlights, improvements and fixes only where useful. Generated GitHub notes are source material, not the finished copy.

Include:

- `Ferripak Core VERSION` and the exact source SHA.
- A download table mapping each archive to its hardware and library filename.
- Raspberry Pi 3: Linux ARM64, GLES and RetroArch requirements. Do not imply support for 32-bit Raspberry Pi OS or arbitrary Linux distributions.
- macOS Apple Silicon: experimental Vulkan/Metal backend, Vulkan selected in RetroArch, bytecode-only cartridges and broader game/frontend parity unverified. Intel Macs are not supported.
- How to verify `SHA256SUMS`, extract the archive and install the core library and `.info` into RetroArch's configured core and info folders while RetroArch is closed. Link to `DEVELOPMENT.md` at `RELEASE_SHA` for details. Games are separate downloads/builds and are not included.
- Observed check coverage, skipped checks, unsigned/not-notarized status where applicable, and runtime prerequisites or minimum OS/libc requirements actually established from the builds. Do not turn the build host's OS version into a tested minimum.

Save notes outside tracked source in the session artifact directory. Show the complete notes and the proposed two-host build/check plan with `ask_user`. Obtain explicit approval before expensive builds and again before publication if notes, assets, source SHA or release status change. Default to a normal published release with the Mac asset labeled experimental; use draft or prerelease only when requested.

## 3. Build and check on matching native hosts

Use existing scripts and the prerequisites in `DEVELOPMENT.md`. Do not add a CI workflow or invent a cross-compiler. If the Pi host, its source checkout or transport is not known, ask the user for it. Never guess SSH destinations or credentials. If either target cannot be built and checked, report the blocker instead of publishing a one-target release.

On Raspberry Pi 3 Linux ARM64:

```sh
FERRIPAK_TARGET=linux-aarch64 JOBS=2 scripts/core/build.sh
FERRIPAK_TARGET=linux-aarch64 scripts/core/check.sh
```

On macOS Apple Silicon:

```sh
FERRIPAK_TARGET=macos-aarch64 JOBS=2 scripts/core/build.sh
FERRIPAK_TARGET=macos-aarch64 scripts/core/check.sh
```

Record each host's source SHA, architecture, OS version, build/check output and dependency inspection in session artifacts. Check the SHA and clean source state before and after each build. Use `file` and `readelf -h/-d/--version-info` on Linux, and `file`, `lipo -info` and `otool -L` on Mac. Require ARM64 libraries and reject dependencies on private build paths or unshipped non-system libraries. Investigate actual runtime dependencies rather than promising a standalone application.

The headless check does not verify RetroArch menus/window integration. Linux AOT coverage needs the separately prepared native test cartridge documented in `DEVELOPMENT.md`; a skipped AOT check is not a pass. Mac AOT remains unverified. If a required build or executed check fails, stop and fix it before releasing; report skipped coverage accurately.

## 4. Package only verified core outputs

Use these exact asset names:

| Asset | Required core files |
| --- | --- |
| `ferripak-core-VERSION-linux-aarch64.tar.gz` | `ferripak_libretro.so`, `ferripak_libretro.info` |
| `ferripak-core-VERSION-macos-aarch64.tar.gz` | `ferripak_libretro.dylib`, `ferripak_libretro.info` |
| `SHA256SUMS` | SHA-256 checksums for both archives, using basenames |

Build each archive on its native host immediately after verification, from the explicit files in `dist/<target>/`. Use ignored output directories such as `dist/releases/v$VERSION/`. For example, with `TARGET` and `CORE_EXT` explicitly set to one of the pairs above and `OUT` an absolute release output path:

```sh
mkdir -p "$OUT"
tar -czf "$OUT/ferripak-core-$VERSION-$TARGET.tar.gz" \
  -C "dist/$TARGET" "ferripak_libretro.$CORE_EXT" ferripak_libretro.info
```

Preserve the target-specific generated `.info`; do not replace the Mac file with the root Linux descriptor. Inspect archive listings and extract into a fresh temporary directory to compare the packaged bytes with the checked outputs. No games, caches, intermediate libraries, credentials or private paths belong in the archives.

Inspect the repository and bundled third-party licenses for binary redistribution obligations and include any required notices/source offers in each archive. Missing or unresolved licensing is a blocker; do not invent a project license. Reinspect the archive contents after adding required notices.

Compute each archive's SHA-256 on its build host. Transfer archives through a user-approved route to the publishing host and verify those source hashes after transfer. Keep provenance/check logs outside uploaded assets. Generate one `SHA256SUMS` in the directory containing exactly the two verified archives:

```sh
shasum -a 256 \
  "ferripak-core-$VERSION-linux-aarch64.tar.gz" \
  "ferripak-core-$VERSION-macos-aarch64.tar.gz" > SHA256SUMS
shasum -a 256 -c SHA256SUMS
```

Do not upload an old `dist/` file just because its filename matches. Both archives must have recorded evidence tying their fresh builds to `RELEASE_SHA`.

## 5. Publish and verify

Immediately before publication, fetch origin again and require clean `main`, `HEAD == origin/main == RELEASE_SHA`, no existing proposed tag/release, unchanged approved notes and unchanged verified archive hashes. Confirm the final notes accurately describe both artifacts and their check results.

Create the tag and release together, explicitly targeting the recorded commit. Do not separately create or push a tag. Use explicit asset paths, not a directory wildcard:

```sh
gh release create "v$VERSION" \
  "$OUT/ferripak-core-$VERSION-linux-aarch64.tar.gz" \
  "$OUT/ferripak-core-$VERSION-macos-aarch64.tar.gz" \
  "$OUT/SHA256SUMS" \
  --repo basiclines/ferripak \
  --target "$RELEASE_SHA" \
  --title "Ferripak Core $VERSION" \
  --notes-file "$NOTES_FILE"
```

For an explicitly requested draft or prerelease, add the corresponding flag. Release creation is the first remote mutation in this publication phase.

If creation fails or its result is uncertain, inspect the live release, tag and assets before doing anything else. GitHub may have created a partial release. Do not blindly retry, overwrite assets, move tags, delete releases or report success; ask before repairing a partial publication.

After creation:

1. Read the release with `gh release view`. Verify its title, exact approved body, requested draft/prerelease status and all three named assets.
2. Resolve the remote tag to its full commit SHA, peeling annotated tags if needed, and require `RELEASE_SHA`. The release's `targetCommitish` alone is not proof of the tag target.
3. Download all three assets into a fresh temporary directory and verify `shasum -a 256 -c SHA256SUMS`. Compare the downloaded manifest with the locally verified manifest, too.

Report the canonical release URL, version, SHA and asset names only after verification. Otherwise state exactly what was published and what remains unverified. Clean up only temporary files created by this invocation; retain build outputs and provenance unless the user asks otherwise.
