# Keep the Chromium sandbox on

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md). Historical Chromium implementation.

## Context

Cartridges contain web code from any author. The POC brief required browser sandboxing to stay enabled.

## Decision

The helper starts CEF with the sandbox on (`no_sandbox = false`) and refuses to run as root. Each launch uses a private profile in `/tmp/cartidgex-profile-XXXXXX`, deleted at exit.

## Rejected alternatives

- Disabling the sandbox or Chromium's GPU blocklist to reach faster rendering paths: considered during the latency work and not done ([0008](0008-software-rendering-headless.md)).

## Consequences

- Game code runs in sandboxed renderers. On the Pi the renderer reported `NoNewPrivs=1` and `Seccomp=2`.
- RetroArch must run as a regular user. Setups that run it as root won't start games.
- The host needs Chromium's Linux namespace sandbox support.
- Because the profile is deleted, `localStorage` and IndexedDB start empty every launch. Games can't save progress yet.

## Parity

No known divergence.
