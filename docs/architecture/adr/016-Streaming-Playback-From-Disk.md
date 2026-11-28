# ADR-016 – Streaming playback from disk

**Status:** Accepted  
**Date:** 2026-11-27  
**Amends:** ADR-006 (decoded audio held in memory), ADR-011 (source of scrub pieces), ADR-015 (memory of stems)  
**Amended:** 2026-11-28, see the amendment below; where it differs from the decision, it applies.

## Context

The engine holds the loaded recording and, with stems on, every stem completely decoded as stereo `f32`: 384 kB per second and track at 48 kHz. A recording of 4:28 with four stems comes to about 515 MB (calculated), more than the 462 MB of a Raspberry Pi 3 A+. ADR-015 requires this to be solved before stems are used there.

The engine runs in the audio callback, which must not block, allocate or read files. It does not only read forwards: a seek reads the audio before the target to prime the stretcher, a loop jumps from its end to its start, and scrubbing reads short pieces anywhere (ADR-011). All tracks must stay aligned frame by frame.

## Decision

**Unpacked cache.** Every track that is played (original or stem) is first unpacked into a file of raw interleaved stereo `i16` at its own sample rate, named by content hash and sample rate, in `<data_dir>/cache/`. Frame *n* is at byte *4n*, so any position is read without a decoder. The cache is derived data: it is not backed up and may be deleted while the server is stopped.

- Stems are unpacked when a package is imported or an analysis finishes; originals after upload or import. A missing file is made when it is needed; this takes as long as decoding it or writing it within the limit below, whichever is longer.
- Unpacking runs block by block on a worker thread, writes a temporary file and renames it.
- Unpacking and receiving uploads flush to the card after every MB (`fdatasync`) and are limited to 3 MB/s, so that writing does not stall reading.
- The cache has a configurable size limit (default 2 GB). The least recently used recordings are removed first, never the loaded one. If the disk is full, the recording does not load and clients are told why.

**Waiting for stems.** If stems are switched on before all of them are unpacked, the original keeps playing and clients show the progress; the stems take over at the current position once they are ready. If the original itself is missing, the recording is silent until it is there, also with progress shown. For four stems of 4:28 the writing limit alone means about 70 s (calculated).

**Blocks in memory.** The engine reads from a fixed pool of blocks (starting value: 8192 frames each), allocated when the recording is loaded. A reader thread fills them and hands them to the callback without locks; used blocks go back the same way. It keeps ready:

- the next 4 seconds from the playhead, following the loop;
- the start of the loop or play range, including the audio needed to prime the stretcher;
- the surroundings of the last requested seek or scrub position.

One block covers the same frames of all tracks, so stems cannot drift apart and the mix stays instant.

**When a block is missing** (after a jump, or if the card is slow), the engine outputs silence and does not advance until the block arrives. It never waits in the callback. The reported position still comes from played samples. A scrub piece whose block arrives after a newer position was requested is dropped; scrubbing may therefore have gaps while the card is being written. Missing blocks during steady playback are counted and logged.

**One path for all platforms.** Server and desktop application use the same code (ADR-014); there is no second in-memory mode.

## Amendment: memory first (2026-11-28)

On the Pi, waiting 10 to 15 seconds for a newly selected recording was not acceptable, and stems could be switched on before they were audible.

- **A recording played without stems is decoded into memory and played from there**, as before this ADR; nothing is unpacked for it. This holds while its decoded size (stereo `f32`) is at most half of the memory available to the system, counting what the audio loaded before gives back. Where the available memory is unknown, the bound is 1 GB. Larger recordings are streamed as described above.
- **Streaming is for stems and for such large recordings.** The stems of the selected recording are unpacked in the background, while the original already plays from memory.
- **Stems can only be switched on once they are unpacked**; until then clients show the progress at the switch. A mix that was stored with stems on plays the original until they are ready.
- **Unpacking and uploads are limited to 3 MB/s only while playback reads from the card**; otherwise they run at full speed.

This replaces the single path of "One path for all platforms" and the waiting described in "Waiting for stems". Consequences: a recording needs its decoded size in memory again, and switching it on takes as long as decoding it.

## Estimates

Calculated, not measured.

| 4:28 recording, original and four stems | Today | Proposed |
|---|---|---|
| Audio in memory | about 515 MB | about 6 MB, independent of length |
| Disk in addition | none | about 257 MB |
| Read rate while playing | none | about 1 MB/s |

## Card measurements

Raspberry Pi 3 A+, one SD card, 2026-11-28. A test script, not the engine: five files of 51 MB, random positions every 50 ms, file cache dropped before each read.

| Condition (2 blocks per track unless noted) | Median | 99th percentile | Maximum | Over 50 ms |
|---|---|---|---|---|
| Idle, 1 block | 14 ms | 15 ms | 17 ms | 0 of 600 |
| Idle | 21 ms | 24 ms | 64 ms | 1 of 600 |
| Writing at full speed, 1 block | 15 ms | 6.0 s | 6.8 s | 200 of 600 |
| Writing 1 MB/s | 21 ms | 24 ms | 1.9 s | 6 of 1200 |
| Writing 1 MB/s, flush each MB | 21 ms | 112 ms | 244 ms | 64 of 1200 |
| Writing 3 MB/s | 21 ms | 279 ms | 2.1 s | 49 of 1200 |
| Writing 3 MB/s, flush each MB | 21 ms | 114 ms | 136 ms | 172 of 1200 |

Flushing each MB makes late reads more frequent but bounds them far below the read-ahead of 4 s. Other cards may behave differently; other writers on the system are not limited by these rules.

## Alternatives considered

- **Starting while unpacking** (all tracks section by section, playing as soon as the beginning is there): shorter wait, but jumps ahead must still wait, and it only works if decoding on the Pi keeps ahead of playback, which is not measured. Can be added later.

- **`i16` in memory:** small change, but about 257 MB for the example, still too much.
- **Decoding while playing:** no extra disk space, but five decoders at once on the Pi, and seeking in compressed files must be exact to the sample in every track.
- **Memory-mapped cache files:** little code, but a page fault can stall the audio callback on a slow card.
- **A smaller format** (mono or lower rate): audibly worse.
- **A low-quality copy in memory for scrubbing:** about 6 MB per track of 4:28; not needed while idle reads are fast. Reconsider if gaps while writing disturb.

## Consequences

- Memory no longer limits the length of recordings or the use of stems.
- `i16` replaces `f32` for playback; sources with more than 16 bits are reduced. Samples beyond full scale, which lossy decoders can produce, are clipped.
- Disk space becomes the limit, and the SD card is written once per unpacked track.
- A seek costs a file read before sound starts; the 500 ms bound of ADR-006 must be measured again.
- The engine needs a way to say "not available yet", and its tests need a source that delivers late.
- The progress of unpacking becomes part of what the server reports to clients, and the interface needs a display for it.
- The engine tells its source what it reads next (playhead, loop, scrub position); the reader decides from that which blocks to keep.
- While the engine waits, it falls behind the shared position, which runs by the clock, until the next seek.

## Verification before acceptance as done

On a Raspberry Pi 3 A+, with a recording of at least 5 minutes and four stems: peak memory; time to sound after a seek; gap-free loop; scrubbing by ear; no missing blocks over a full playback, also while an upload is analysed; time to unpack.

## Steps

1. Unpacked cache with size limit; no change to playback.
2. Engine reads through a block source; first implementation from memory, behaviour unchanged.
3. Reader thread and block pool; remove the in-memory audio.
4. Measurements on the Pi; adjust block size and read-ahead.
