# Share frames, input and audio through one memory channel

**Status:** Superseded by [0015](0015-flat-workspace-and-platform-targets.md). Historical Chromium implementation.

## Context

RetroArch calls `retro_run` on its own schedule and expects a frame every call. Chromium paints on its own threads. The POC brief asked to keep browser callbacks and RetroArch frame submission apart through a bounded frame buffer. GPU-buffer sharing was out of scope.

## Decision

The core creates one anonymous memory file (`memfd_create`) holding the `Channel` struct from `cartidgex/src/channel.hpp`, and both processes map it. It contains:

- **Video:** one 640 x 360 BGRA slot, a `paints` counter and a `video_busy` try-lock. CEF copies its latest paint in. The core copies it out only when `paints` changed, otherwise it resubmits its last picture.
- **Input:** an atomic button mask, an A-press counter and a `heartbeat` timestamp written every frame.
- **Audio:** an 8192-frame stereo ring of 16-bit samples with read and write positions.
- **Control:** `stop`, `reset` and `ready` flags and a short error message.

Neither side waits for the other. If the slot is busy, the reader or writer skips this turn.

## Rejected alternatives

- GPU-buffer sharing: out of the POC scope.

## Consequences

- RetroArch never blocks on Chromium. A slow page repeats frames instead of stalling the frontend.
- Stale frames are dropped, not queued, so the picture is always the newest paint.
- Each frame costs two CPU copies of 921,600 bytes, measured at about 1 to 2 ms each on the Pi.
- Size, frame rate and sample rate (640 x 360, 30 fps, 48 kHz) are compiled into both binaries. Changing them means rebuilding the core and helper together.
- The heartbeat doubles as pause detection ([session lifecycle](../features/session-lifecycle.md)).

## Parity

No known divergence.
