# ADR 0011: Cooperative pause/resume for real downloads

- **Status:** Accepted for Phase 5
- **Date:** 2026-11-29
- **Resolves:** P5-10 user request (pause/resume controls in Downloads);
  `Stage::Paused` already existed in the state machine but had no engine path.

## Context

Downloads currently support only cooperative cancellation: `CancelToken` is
polled at chunk boundaries and a cancelled download discards its `.part` file.
The job state machine already defines `DOWNLOADING -> PAUSED -> DOWNLOADING`,
but no operation can set that state. P5-10 asks for real pause/resume controls;
DESIGN.md §8 forbids fabricating speed/ETA or progress, so the job layer needs
real byte events from a resumable download.

## Decision

1. **Pause is cooperative and download-only.** `pause_job` is accepted only
   while a job is in `DOWNLOADING`; it records a `PAUSED` event with the last
   real byte count and keeps the job thread alive. Cancellation still wins at
   any time (including while paused) and rolls back as before.
2. **Partial bytes are preserved, not discarded.** A new `PauseToken` is
   checked at each chunk boundary. When set, the engine returns a typed pause
   carrying the number of valid bytes already written to `<destination>.part`.
   That file is *not* removed on pause (unlike every other failure).
3. **Resume uses HTTP Range.** The engine re-requests the same official URL
   with `Range: bytes=<n>-` and appends to the preserved partial file. The
   server's `Content-Length` on a range response is checked against
   `declared_size - n`; if the server ignores the Range and returns the whole
   body, the partial is discarded and the download restarts honestly from zero.
4. **SHA-256 remains over the whole artifact.** On resume the hasher is seeded
   with the preserved bytes before the remaining chunks are processed, so the
   final digest is still compared with the official checksum. No verification
   is skipped or weakened and no checksum is invented.
5. **Progress, speed and ETA come only from real events.** The engine's
   existing cumulative-byte callback feeds job events; the bridge exposes
   byte counts and computes speed/ETA from timestamped byte events. When a
   measurement is unavailable the UI shows "unavailable", never a guess.
6. **Everything else is unchanged**: URL/redirect policy, hard size cap,
   extraction, receipt, rollback, and consent-gated activation.

## Consequences

- A paused job is not terminal: it can be resumed or cancelled, but no other
  action applies. Process death while paused is recovered like any orphaned
  job (failed + staging cleaned), because the in-memory pause token is lost.
- Servers that do not support Range degrade to a fresh download; the UI still
  shows real bytes/progress, never a fake continuation.
- Tests use loopback fixture servers that exercise Range; no test downloads
  from a real vendor host.

## Revisit when

- Another stage needs pause (requires its own resume semantics and ADR), or
- A provider requires multipart checksums instead of a whole-file SHA-256.
