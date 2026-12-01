# Serve each game from a private https origin

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md). Historical Chromium implementation.

## Context

Web games use ES modules, `fetch()` and WebAssembly. Under `file://`, browsers block or mistype many of these. The games must also work with no internet connection, and the brief offered either a loopback-only web server or a CEF resource handler.

## Decision

The helper registers a CEF resource handler for `https://game.invalid/` in `cartidgex/src/host.cpp`. Every request is answered from the cartridge ([0009](0009-cgx-cartridges.md)):

- Only GET requests under the origin. A missing file returns 404 and logs "Missing game asset".
- `.js` and `.mjs` are served as `text/javascript` and `.wasm` as `application/wasm`. Other types come from CEF.
- Every response carries a strict Content-Security-Policy: same-origin assets only, plus WebAssembly.
- Navigation away from the origin and popups are blocked. Chromium's background networking is off.

`.invalid` is a reserved top-level domain, so the name can never resolve on a real network.

## Rejected alternatives

- Loopback web server: offered by the brief. It would open a listening port that other local programs can reach, and add a server to start and stop.

## Consequences

- Modules, `fetch()` and WebAssembly behave as on a normal https site, offline.
- No port is opened and nothing is extracted to disk.
- Games must bundle every asset and use relative URLs. CDN scripts, fonts and external APIs don't load.
- A new file type with a strict MIME requirement may need an explicit entry in the handler.

## Parity

No known divergence.
