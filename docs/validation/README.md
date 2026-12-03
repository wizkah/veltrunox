# Validation

Verification results, the environment they were obtained in, and their remaining limits are recorded here.

## Phase 1 – Scaffold and browser feasibility (2026-11-21)

Environment: macOS (Apple silicon), Rust 1.99.1 stable, Flutter 3.50.1, `flutter_rust_bridge` 2.13.0, `wasm-pack`; browser: the built-in browser pane of the development app.

| Check | Result |
|---|---|
| `cargo fmt`, `cargo clippy -D warnings`, `cargo test` over the workspace | Pass |
| `dart format`, `flutter analyze`, `flutter test` (two widget tests with a fake recording source) | Pass |
| Native vertical slice: HTTP client adapter lists recordings served by the real server router (integration test) | Pass |
| Browser vertical slice: the Flutter web build loads the Rust client core as WASM through `flutter_rust_bridge`, fetches the recording list from the running server over HTTP and shows it | Pass (manual, and automated, see below) |
| Automated browser test (Playwright, headless Chromium): real server, built web app, expects both recordings and "Verbunden" and no console errors; fails when an expectation is wrong | Pass locally |
| Real-time channel: the server greets over WebSocket; the Rust client core (`ewebsock`) receives the greeting, an `rxrust` pipeline (`map`, `distinct_until_changed`) reduces events to status changes, and the Flutter UI shows "Verbunden" | Pass natively (integration test with the real router) and in the browser (manual, once) |
| GitHub Actions CI on `main` (Rust, Flutter, web build incl. check that generated bridge code is up to date), ubuntu-latest | Pass (run of 2026-11-21) |
| `rxrust` in the browser | Pass: the pipeline runs inside the WASM client core in the manual browser run above |

Limits:

- The browser test covers one browser (Chromium) and one happy path, with the server on another origin (exact origin allowed by a server setting). Other browsers, disconnect and reconnect are not tested.
- The WASM bundle is built without threads: `flutter_rust_bridge_codegen build-web` requires nightly `-Z build-std`, so `scripts/build-web.sh` calls `wasm-pack` on stable. The browser warns that buffers cannot be shared without cross-origin headers.
- Without threads, bridge functions must be `async`: a synchronous function is dispatched to a worker pool and panics in the browser ("fail to create WorkerPool"). Verified with `watch_connection`.
- The channel only carries the greeting. Reconnection, the real message set, throttling and clock synchronisation are not implemented or examined.
- The first CI web-build run took about 12 minutes because it compiled the codegen and `wasm-pack` from source; the tools are cached now (not yet measured).

## Phase 2 – Domain, real-time state, persistence (2026-11-21)

Environment: macOS (Apple silicon), Rust 1.99.1 stable, native only.

| Check | Result |
|---|---|
| `cargo fmt`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace` | Pass |
| `cargo check --target wasm32-unknown-unknown` for core, protocol, client app, client adapters and bridge | Pass |
| Domain and protocol unit tests: transport operations, position extrapolation with speed and loop, value ranges, version check, wire formats, boundary validation | Pass |
| Persistence tests (in-memory and file database): settings and bookmarks survive reopening, stale versions conflict | Pass |
| Integration, real server and Rust clients: a seek by one client reaches another; a client joining during playback gets the current state first; concurrent intents give every client the same final state; a rejection reaches only its sender; invalid values are refused at the server | Pass |
| Reconnection, real server and Rust client (separate runtime dropped and restarted on the same port): the channel reports the loss, refuses sending meanwhile, reconnects and receives the current state; a channel started before the server exists keeps retrying until it appears | Pass (native, repeated runs) |
| Backoff policy unit tests: delays double up to the cap, a greeting starts them over, a failure and its close schedule one retry | Pass |
| Flutter: `dart format`, `flutter analyze`, `flutter test` (player bar and library with a fake player source) | Pass |
| Browser (Playwright, headless Chromium, real server, built web app): two clients share select, play and pause; a client joining during playback shows the running state | Pass (two runs) |
| GitHub Actions CI on `main` (Rust, Flutter, web build), ubuntu-latest | Pass (run of 2026-11-21; the first run failed on a race in one of the new tests, fixed) |
| Integration: label announced to other clients and loadable; stale edit yields 409 and loses nothing; restart keeps recordings, bookmarks and playback settings, the server starts idle | Pass |

Limits:

- The browser test covers one browser (Chromium), two clients on one machine and the play/pause path; speed, tuning and key controls are covered by widget tests only. Buttons are pressed with `dispatchEvent('click')` because another accessibility node covers them for real clicks.
- Latency between clients is not measured; the tests only show correctness.
- Not covered: server ping timeout, the periodic clock measurement (only its start at connection is exercised), clock offset against a real offset, any authentication.

## Phase 2 – Reconnection in the browser (2026-11-21)

Environment: macOS (Apple silicon), headless Chromium (Playwright), real server binary, web app built with `scripts/build-web.sh`.

| Check | Result |
|---|---|
| The page shows "Verbunden"; the server process is stopped; the page shows "Getrennt"; the server is started again on the same port and data directory; the page shows "Verbunden" without reload | Pass (repeated; the same test failed against a stale web build without the reconnect code) |

Limits: one browser, one outage of a few seconds (first backoff steps only); the 30 s cap and long outages are covered by the native unit tests only. CI integration of this test is not yet run on GitHub.

## Phase 3 – Playback engine (2026-11-21)

Environment: macOS (Apple silicon), Rust 1.99.1 stable, native only; synthetic sine signals, no recorded music, no listening test, not run on a Raspberry Pi.

| Check | Result |
|---|---|
| Engine at 0.5×, 1× and 2×: measured frequency of a 440 Hz sine stays within 8 Hz; progress of the position matches the speed within 30 ms | Pass |
| Pitch shift of +12 semitones doubles the frequency (within 16 Hz) without changing progress | Pass |
| Device rate 48 kHz with a 44.1 kHz file: pitch and duration unchanged | Pass |
| Loop over 500 ms, several wraps: no 10 ms window falls below 0.4 RMS (no gap or dropout), position stays inside the loop | Pass |
| End of recording: engine finishes and renders silence; seek lands on the new position | Pass |
| Player decisions (load, settings, seek only on jumps, silent scrubbing and resume, no audio file) with a recording sink | Pass |
| WAV file decodes; mono is doubled; a text file is refused | Pass |
| Directory import: formats, order, duplicates by content hash, titles, missing directory | Pass |
| Real server with a WAV in `VELTRUNOX_MEDIA_DIR`: the recording is listed, the default device opens at 48 kHz | Pass (manual, once; no sound played) |

Limits:

- Sound quality, the audible loop wrap (tolerance still to be set) and latency from choosing a position to sound are not measured. They need a listening test and measurement on the target hardware.
- Position is reported as the frames handed to the stretcher; the sound leaves it up to its input latency later. The latency is not yet measured or compensated.
- Whole files are held as `f32` in memory; memory use on the Pi is not measured. Only WAV is decoded in a test; MP3, FLAC, M4A, OGG and AIFF rely on `symphonia` and are not tested here.
- The server clock and the device clock are not compared; a long-running drift between them is not corrected.

## Phase 3 – Latency, load and memory on Mac and Raspberry Pi (2026-11-21)

Environment: Mac: macOS (Apple silicon), release build of the server. Pi: Raspberry Pi 4 Model B (4 cores, 4 GB), Debian 12 (bookworm), kernel 6.12.47, governor `ondemand`, no throttling reported before and after; the release server was cross-built on the Mac (`cargo zigbuild`, target `aarch64-unknown-linux-gnu`, glibc 2.36) against the Pi's `libasound`. Audio output: Mac default device, Pi headphone jack (`alsa:plughw:CARD=Headphones,DEV=0`). Input: one synthetic recording (3 min, 44.1 kHz stereo WAV, quiet chords with noise). Load generator: two WebSocket clients on the same host (loopback), or on the Mac against the Pi.

| Check | Mac | Pi |
|---|---|---|
| Seek by one client until the other client receives the state, loopback, paused (500 runs) | p50 0.35 ms, p99 1.3 ms, max 2.3 ms | p50 0.30 ms, p99 1.0 ms, max 1.0 ms |
| Same, playing | p50 0.24 ms, p99 2.0 ms, max 9.8 ms | p50 0.61 ms, p99 1.1 ms, max 2.1 ms |
| Same, Mac client against the Pi server over the home network (500 runs each) | – | paused: p50 4.9 ms, p95 13.6 ms, p99 21.4 ms, max 35 ms; playing: p50 4.9 ms, p95 13.0 ms, p99 23.1 ms, max 43 ms |
| Ping round trip over the channel | p50 0.04 ms | loopback p50 0.2 ms; network p50 4.7–5.0 ms, p99 18–24 ms |
| Server CPU while playing (8 s window; 1×, 0.5×, 2×, 1× with +5 semitones, 0.75× with +3 semitones and loop), share of one core | 4.1–4.6 % | 15.3–15.8 % |
| Server CPU idle, no playback | 0.1 % | 1.4 % |
| Server memory while a 3 min recording is loaded (decoded to 32-bit float) | about 68–70 MB | 72 MB (RSS) |
| Server memory idle | – | 9 MB (RSS) |

Limits:

- Latency covers the path from one client's intent to another client's received state. The time from choosing a position to audible sound is not measured: it needs the audio output latency, which cannot be observed without a loopback or microphone measurement. Sound quality, the loop wrap and underruns were not judged by ear.
- CPU stays flat across speed and pitch settings, which suggests the stretcher runs continuously; whether this holds for other material was not examined. Headroom on the Pi is large for one stream; several clients, a browser on the same Pi and long recordings were not combined.
- The Mac's memory figure is the physical footprint (`footprint`); `ps` RSS under-reports it because macOS compresses pages. The Mac's idle footprint reading was not usable. Memory grows with recording length (about 21 MB per minute of stereo audio at 44.1 kHz after decoding); long recordings were not measured.
- The first Mac run reported a buffer underrun message on stream start; it did not recur in later runs. The Pi's default device (HDMI, nothing attached) produced continuous ALSA errors (`snd_pcm_avail_delay`); the headphone device did not, so the device choice matters on the Pi.
- Network figures come from one Mac on an unknown link type (Wi-Fi or Ethernet) at one time of day; the spread (p99 above 20 ms) is probably the link, not the server.
- One measurement run per setup; no repeated runs, no clock offset or drift measurement.

## Phase 4 – Analysis of tuning, key and tempo (2026-11-22)

Environment: macOS (Apple silicon), release build, native only. Not run on the Raspberry Pi.

| Check | Result |
|---|---|
| Unit tests on synthetic inputs: tuning at 440, 432, 447.5 and 428 Hz found within 0.5 cent (peak lists); C major and D minor from chord sequences, key follows a given tuning; tempo 97.3, 120, 143.7 and 88 bpm within 0.35 bpm from pulse trains; 65 and 190 bpm fold to 130 and 95 | Pass |
| End to end on synthesised audio (40 s, chords struck on every beat, A4 435 Hz, C major, 100 bpm): tuning within 3 cents, C major, tempo within 1 bpm; silence gives "no tonal content", a fraction of a second "too short" | Pass |
| Background analysis, real server, in-memory store, a 30 s synthesised WAV: a client is told about the change, the library shows the result (C major, tempo within 1 bpm, tuning within 1 Hz), the stored result equals the shown one; a recording without audio reports why it failed; an unknown recording gives 404 | Pass (integration test) |
| Library over HTTP with the real server on the six bounces (release build, file database, no audio device): all six analysed during start-up, results as in the row below | Pass (manual, once) |
| Playback pitch follows the recording's own tuning; a tuning that arrives while the recording is loaded corrects the pitch without other commands | Pass (unit test of the player logic; not heard) |
| Flutter widget tests: analysis line, pending and failed states, refresh on a notice, re-analyse button, reset buttons, wanted tempo (valid, out of range, not a number) | Pass |
| Browser tests (Playwright, Chromium, rebuilt web app): library, two clients sharing the player, reconnect | Pass after adapting the recording locators to the new tile (it now contains a button) |
| Six real rehearsal bounces (MP3, 73–268 s) | Results plausible, no reference values: first song C♯ minor at 148 bpm, A4 440.7 Hz; second song E major at 122 bpm, A4 439.2 Hz; three variants of one 73 s take: G♯ minor at 100 bpm, A4 443.5 Hz. Decoding 0.1–0.2 s, analysis 0.1–0.4 s per file on the Mac |

Limits:

- The synthesised audio is one idealised case (clean harmonics, no noise, one tempo, one key). Noisy, dense or detuned mixes, minor keys end to end and other tunings are covered only by the real bounces, which have no known values.
- The real-recording results were judged from knowledge of the songs, not measured against a reference. Confidence ratios of the key were 1.01–1.03 for all files, so they separate nothing yet.
- The tempo of one 73 s take came out as exactly 100.0 with the lowest confidence; whether that is the true tempo or a rounding to the search grid is not examined. Tempo changes inside a recording are not covered.
- Timing on the Raspberry Pi is not measured. The analysis decodes the file a second time next to playback; memory with both at once is not measured.
- The browser tests do not look at analysis values: the browser server has no audio files. The analysis display is covered by widget tests only.
- That the tuning shift is audible and right (a recording analysed at 443 Hz played at 440 Hz) was not listened to.

## Phase 4 – Waveform and recording length (2026-11-22)

Environment: macOS (Apple silicon), debug build, native only. Not run on the Raspberry Pi, not run in a browser.

| Check | Result |
|---|---|
| Unit tests of the level builder: scaling and clamping (out-of-range and NaN samples), level count and block counts, coarse blocks hold the extremes of the finer blocks they cover, odd block counts | Pass |
| Storage in a real SQLite store: levels and length round-trip, a second save replaces the first, a missing recording is refused; recordings with a result but without length or waveform are scanned again | Pass |
| Real server, a 30 s synthesised WAV: length 30 000 ms, finest level of 1 024 frames per block with the expected block count, peaks over HTTP match the block count and are ordered, an unknown level gives 404, an unscanned recording gives 404 | Pass (integration test) |
| A scan whose analysis finds nothing (silence) still stores waveform and length | Pass (unit test with a fake analyser) |
| A seek or loop end beyond the stored length is refused; the length is known after a restart without decoding | Pass (unit tests) |

Limits:

- The waveform was not compared with a real rehearsal recording or drawn; the first consumer is the timeline control. Size and scan time on real files and on the Pi are not measured.
- The length comes from the decoded sample count, not from the container; for lossy formats it can differ from the player's value by the codec delay.

## Release package and scan on the Raspberry Pi (2026-11-22)

Environment: Raspberry Pi 4 Model B (4 GB), Debian 12, kernel 6.12.47, no throttling before and after (`get_throttled` 0x0), 45 °C. Package from `scripts/build-release.sh pi` (cross-built on the Mac), installed with `install.sh` as the `veltrunox` systemd service; configuration: `0.0.0.0:8080`, headphone device, import directory with the six real bounces (MP3, 73–268 s). Client for the timings below: the Mac over the home network.

| Check | Result |
|---|---|
| Fresh install: service starts, imports six files, opens the audio output (48 000 Hz), serves the web app (HTTP 200) | Pass |
| All six bounces analysed after the first start (within about 40 s of the restart), results equal to the Mac values in kind (e.g. first song C♯ minor, 148 bpm; second song E major, 122 bpm) | Pass (manual, once) |
| Repeated scan of two files (268 s MP3 and a similar one), start to "done": 6.6 s and 6.2 s; process memory peaked at about 190 MB (about 35–55 MB otherwise; sampled every 0.25 s) | Measured, two runs |
| Waveform of the 268 s file: 7 levels, finest 12 550 blocks (25 100 B), coarsest 197 blocks (394 B) | Measured |
| Web app from the Mac: `main.dart.js` 0.8 MB compressed in 0.74 s, index 0.23 s | Measured, once |
| Idle load of the service after the scans | about 0 % CPU (`top`) |

Limits:

- Nothing was listened to; sound, scrubbing and loop on the Pi are not judged here. Latency to the audible tone is not measured (needs a loopback).
- Scan time and memory come from two runs on one file type; a scan next to playback, several clients and a browser on the Pi were not combined. The scan time includes the decode and the analysis, so the two are not separated.
- Web app timing was taken from a Mac over the network, not from a phone or from the Pi's own browser.

## Output volume and pause alignment (2026-11-22)

Environment: macOS (Apple silicon), debug build, native tests; Raspberry Pi 4 Model B (Debian 12), release build cross-built on the Mac, card `Headphones` (mixer control `PCM`, range −102.39 to +4.00 dB). The Pi checks used a small script as the client (WebSocket on the Pi itself), no browser and no listening.

| Check | Result |
|---|---|
| Unit tests: volume limits (0–100, 101 refused), volume changes without a recording and survives selecting, wire format and round trip, a volume command is validated in the client core, the service publishes a volume change without storing it with a recording | Pass |
| Unit tests of the mapping: percent to millibel and back for 0, 1, 25, 50, 99, 100; a 100 dB range is cut to 60 dB; card name from the device name; engine gain 0 at 0 %, 1 at 100 % | Pass |
| Unit tests of the player core: a volume change reaches the output also without a recording, also the first one after start-up; an unchanged volume sends nothing; pause puts the engine on the frozen position, play afterwards sends no seek | Pass |
| Gain ramp of the render thread: steady, moving and unity gain | Pass (unit tests) |
| Flutter widget tests: the slider shows the shared volume, a drag sends commands; throttle passes the first and the latest value and nothing after dispose; time until the next tenth at speed 1 and 2 | Pass |
| Pi, real mixer, one client: the state at start-up carries the mixer's value (−19.88 dB shown as 60 %); setting 30 / 100 / 0 / 60 % is broadcast to the client and read back on the mixer as −38.00 dB / +4.00 dB / minimum / −20.00 dB; 101 is refused with a message | Pass (manual, once) |
| Pi, real browser: two browser windows on the web app; the volume slider works and a change shows in the other window (reported by the user, not measured) | Pass (manual, once) |

Limits:

- The fallback gain on a device without a mixer was tested only as the gain ramp and the mapping; it was not listened to, and no second client watched the Pi's mixer value beyond the two browser windows above.
- Whether the slider steps feel even to the ear (the 60 dB span, the squared fallback curve) is not judged. Nothing was listened to.
- The pause alignment is checked at the level of the commands sent to the engine; whether repeated pausing no longer shifts the sound was not measured on the Pi.
- The evenness of the displayed tenths was judged by eye in a browser by the user, during playback and after pausing ("feels right"); it was not measured. The position is still read through the bridge call, so a slow call would still show.
- A volume changed outside the server (for example with `alsamixer`) is not noticed until the next change through the server.

## Position slider, live speed and tuning field (2026-11-22)

Environment: macOS (Apple silicon), debug and wasm builds, native and Flutter tests, Playwright with the web app; one Mac server with one real MP3 for a browser check; Raspberry Pi 4 Model B (Debian 12), release build cross-built on the Mac and installed with `install.sh`.

| Check | Result |
|---|---|
| Rust: the client fetches the length from the waveform endpoint of a running server (30 000 ms for a 30 s file) and gets an error for a recording without a scan; a tuning is in range from 300 to 500 Hz and not outside (including NaN) | Pass (tests) |
| Flutter widget tests: the position slider follows the position and spans the length, is absent and asks for no length without an analysis, sends scrub commands while dragged and the final position on release; the speed slider sends while dragged and shows the wanted tempo before the state arrives; the tuning field sends a confirmed value (decimal comma), shows a message for 600 Hz and for text, and there is no tuning slider; a throttle cancelled by the final value does not deliver the older value afterwards | Pass |
| Playwright (library, two clients, late joiner) | Pass |
| Browser against a local server with a real MP3, paused: a click on the position slider moved the position to 2:14.5 and the display followed; dragging the speed slider to 1.38× showed 203,7 bpm (148,0 bpm recording); 432 in the tuning field set 432 Hz; 600 showed a message and kept the value | Pass (manual, once, by eye) |
| Pi: the installed service starts, lists the recordings and reports the audio output at 48 kHz | Pass |

Limits:

- Nothing was listened to. Whether scrubbing and position jumps sound right (muted fallback while dragging), whether the tempo follows the slider cleanly while dragging and how the tuning field sounds on the Pi is not judged.
- The position slider appears only for analysed recordings (the length is read once the scan is done); a recording whose analysis failed shows none.
- Whether the slider handle briefly jumps back after the release before the new state arrives was not examined; it was not measured how often the bridge calls arrive while dragging.
- The slider was tried with mouse input in one browser, not on a touch device.

## Audible scrubbing (2026-11-22)

Environment: macOS (Apple silicon), native tests; Raspberry Pi 4 Model B (Debian 12), release build installed. Prompted by the first listening on the Pi, where dragging the position handle was silent and the time display ran on.

| Check | Result |
|---|---|
| Unit tests of the engine: a scrub piece is audible from the first frames, plays as recorded (440 Hz measured as 440 Hz), is soft at both ends and silent after 120 ms; a new position overlaps the old piece without a gap; stopping silences it and normal playing works afterwards | Pass |
| Unit tests of the player core: one piece per new position, none while the handle is held still, the running state is not touched while dragging, the release puts the engine on the final position and resumes (or stays paused) | Pass |
| Unit test of the shared state: the position holds while scrubbing and runs on after the release | Pass |
| Pi: the new build is installed and the service starts | Pass |
| Pi, listening by the user: scrubbing sounds good (reported, no details on length, loudness or clicks) | Pass (manual, once) |

Limits:

- The listening was one informal session; clicks, piece length and loudness against normal playing were not judged separately. Whether the time display holds under the handle was not examined separately.
- The pieces play at the recording's own speed and pitch; speed, key and tuning settings do not apply to them.
- Reason for playing from the recording directly: after a seek the time stretcher needs about 55 ms before sound comes out (measured at 44.1 kHz), too long for dragging at 20 positions per second.

## Playing on while the position handle rests (2026-11-22)

Environment: Flutter widget tests; Raspberry Pi 4 Model B, release build installed.

| Check | Result |
|---|---|
| Widget tests: after 130 ms without movement the final position is reported once (playback goes on), the release then reports nothing more, and moving again scrubs again | Pass |
| Pi: new build installed, service starts | Pass |
| Widget tests: a stopped recording plays on after the rest and is stopped again on release; a running one gets neither play nor pause | Pass |
| Pi: build with this behaviour installed, service starts; listening check by the user: a stopped recording plays on while the handle rests and stops on release | Pass (reported as working, no further detail) |

| Pi: listening check by the user (playing on after a rest; repeated pause and resume) | Pass (reported as good, no further detail) |

Limits: the 130 ms rest time was chosen by estimate (the scrub piece lasts 120 ms). While playing on, the handle stays where it was held and does not follow the position until it is let go. The listening check was informal; no drift measurement over many pauses.


## Library length, library notice, analysis percentage, several uploads, languages (2026-11-22)

Environment: macOS (Apple silicon), debug builds, headless Chromium (Playwright) with the web app rebuilt by `scripts/build-web.sh` (browser language set to German), real server on a temporary data directory. Not run on the Raspberry Pi and not with real recordings.

| Check | Result |
|---|---|
| Rust workspace tests, `cargo fmt --check` | Pass |
| Library entry carries the length (protocol round trip, HTTP upload test: 3 s file lists 3000 ms once scanned) | Pass |
| `library_changed` is sent after upload and rename (hub notice in the HTTP tests; wire format and client mapping in unit tests) | Pass |
| Percentage: wire format, steps of 5 points only while running, mapping of the scan stages onto 0–100 (unit tests); a first version overflowed in the scan stage and was caught by the browser run, now covered by a test | Pass |
| Flutter tests (258): several files sent one after the other with summary and a refused file among them; running analysis with percent; length in the details; reload on `library_changed`; controls dead and dragged value reset without a connection; conflict notice; language switch, start language, server reasons and decimal separator per language | Pass |
| Playwright, 9 runs plus the reconnect run | Pass |

Limits: the weights of the scan stages (decoding 40 %, waveform 5 %, analysis 55 %) are estimates, not measured. English texts were not reviewed by a native speaker. Texts of the browser's own widgets keep the browser's language. The upload of several files was tested with fakes in Flutter and with one file at a time in the browser (the file dialog of the browser test supplies one file); the progress display was not watched in the browser during a long scan.

## Upload progress in bytes (2026-11-23)

Environment: macOS (Apple silicon), debug builds, headless Chromium (Playwright) with the web app rebuilt by `scripts/build-web.sh` (browser language German), real server on a temporary data directory.

| Check | Result |
|---|---|
| Rust workspace tests, Clippy, `cargo fmt --check`, `wasm32` build of the client core | Pass |
| Server: a body sent in four slow chunks yields increasing `received_bytes` under the given id and none above the file size; an upload without an id reports nothing; a malformed id is refused with 400 (`tests/upload.rs`) | Pass |
| Wire format of `upload_progress` and its mapping in the client core (unit tests) | Pass |
| Flutter tests (262, one new): the percentage follows the reported bytes | Pass |
| Playwright, 10 runs: a 20 MB file sent through a throttled connection (Chromium network emulation, 5 MB/s upload) shows "Wird hochgeladen: … – n %" in the browser, then "Hochgeladen" | Pass |

Limits: the percentage counts bytes the server has received, not bytes the browser has handed to the network, so it follows the real transfer only as closely as the server's reads do. Not checked: an upload to the Pi over Wi-Fi, several clients uploading at once, a file larger than the browser's memory allows (reading the file into memory is unchanged).

## Bookmark exchange and API tokens (2026-11-25)

Environment: macOS (Apple silicon), debug builds, headless Chromium (Playwright, browser language German) with the web app rebuilt by `scripts/build-web.sh`, real server on a temporary data directory. Not on the Raspberry Pi, not with a real MCP client or LLM.

| Check | Result |
|---|---|
| Rust workspace tests, Clippy, `wasm32` build of the client core and the bridge | Pass |
| Server (integration tests over real endpoints): replace all bookmarks of a recording in one transaction, with all-or-nothing validation and the check against a known length; library and per-recording export as JSON and CSV; import as JSON and CSV with preview, conflicts by version, overwrite, per-recording outcome and a file that cannot be read; the import schema; API tokens (made once, listed without their text, reach cut to the user's rights and to reading or editing bookmarks, accepted on HTTP and on the real-time channel, ended by revoking, deactivating or deleting the user) | Pass |
| Bookmark ids are not used twice: a bookmark made after the last one was deleted gets a new id; stored bookmarks keep id and version through the migration | Pass (unit tests) |
| `veltrunox-mcp`: protocol and tools against a fake server (15 tests) and the real program against a real server with real tokens (4 tests: read and write, read-only token refused, wrong token, no token) | Pass |
| Client core against the real server (5 tests): export, preview, apply, conflict, overwrite, unreadable files, token flow | Pass |
| Flutter (310 tests, 37 new): export controller and file names, import controller (preview first, overwrite refresh, apply, close), exchange menu and preview dialog, rights hide the import, token dialog (list, make with the text shown once and copy, revoke after a confirmation naming the token, refusals), no token entry for a guest; `flutter analyze`; `flutter build web` | Pass |
| Playwright, new file `z-exchange.spec.ts` (6 tests): library export as JSON and CSV downloads with the right file names and content; export of one recording from the player; import with preview that writes nothing, cancel, apply; conflict and overwrite; an unreadable file; making, copying, using and revoking an API token | Pass: 6 of 6 in 8 runs of the file, and the whole suite (16 tests) in 4 runs in a row |

Found by the browser run: a browser saves a file by download and `file_picker` then reports no location, which the app took for a cancelled save, so no "Saved" notice appeared; in a browser a download counts as saved now.

Limits:

- The slow-upload test (`upload.spec.ts`, upload progress) failed in about every second to third whole-suite run, also on a clean checkout without the exchange menu, while the application was correct: the page showed the progress ("… – 17 %") the whole time. Flutter web carries a status as the `aria-label` of its accessibility node; the only text node of the sentence is the screen-reader announcement, which is not always updated, and the test looked for that text. It looks for the label now (`getByLabel`); 14 whole-suite runs in a row passed afterwards (7 on a clean checkout of the same state). The sentences a dialog says about a finished or failed import reach the page only as that announcement, so the new tests check what the dialog ends in and what the server holds (the sentences are checked by the widget tests); a press on "Apply" waits for the preview first, because the button exists but cannot be pressed while the file is still being checked. The accessibility layer also names the new-token field but does not carry the token text; the text is read from the clipboard in the test. That a status sentence of a dialog is not exposed as a node of its own is a limit of the accessibility layer found here, not examined further.
- The player export test selects a recording on the shared server, so the file is named to run last: the shared-player tests expect that none is selected.
- Not checked: the Raspberry Pi, other browsers, the look on a device, the language switch in the new dialogs, an import file above 2 MB (the server's body limit), the MCP program with Claude Desktop or Claude Code and with a language model that works out regions, transport over TLS (the token travels unencrypted until ADR-008 is in use).

## macOS application (2026-11-26)

**Environment:** Apple silicon Mac, macOS 27.0, Xcode 26.2, Flutter 3.50.1; release build. Temporary data directory with one generated test tone and one test user, both created with the headless program.

**Checked in the running application:** the build with the Rust library and the web app in the bundle; start without any sign-in; library and analysis values; play and pause (position advances; the sound itself was not listened to); settings dialog; refusal to switch the server on without a user, leading to the user administration; switching it on with port 8080 over plain HTTP (addresses shown, sign-in required, web app served from the bundle, a browser on the same Mac signs in and shows the same position); switching it off (port closed, the browser reports the lost connection, the application stays connected).

**Checked by tests only:** the owner token being refused by the network endpoint, a busy port, the server starting again after a restart, HTTPS (through the Dart bindings, not the application).

**Not checked:** keyboard input in the application (background automation could not type into it, so this needs a check by hand), adding a recording through the file dialog (the dialog opens; a first build lacked the file access entitlement), saving exports, clipboard, keyboard shortcuts, audible output, access from a second device and the firewall prompt it may cause, a debug build.

## Stems, mixer and structure analysis (ADR-015), 2026-11-26

Environment: macOS, Apple M3, 8 GB; debug server, release web build in the built-in Chromium pane.

- Rust workspace tests and Clippy, Flutter analysis and tests (348), `wasm32` build of the bridge, `flutter build macos` and the Playwright suites (16 + reconnect) passed. One export test of the Playwright suite failed once on a notice found twice and passed on the repeat.
- Tests cover: package import, export and delete through the endpoints; refusal of unusable packages; the mix shared between clients and reset by new stems; gains of the engine on synthetic stems (mute, solo, change without a jump); analysis jobs with a stand-in program.
- One real run of the analysis program (environment of the trial, not installed with `install.sh`) on a 194.6 s song: about 57 s, four stems of 14 MB together, eleven section regions.
- Mixer in the browser at 1400×900 and 375×812: four lanes, one playhead, switch, mute and solo.

Update after splitting and region creation were separated and the clock offset fix: Rust workspace tests, Flutter analysis and tests (348), web build and the 16 Playwright tests passed (the reconnect run was not repeated). One real run of the new program on a recording from the user's bounces: splitting about 28 s and creating regions about 20 s, both with progress in small steps. Not checked: the new mixer buttons and the library mark by eye, the new jobs through the server with the real program, the playhead fix in the running application, the macOS build.

Limits: nothing was **heard** (the server had no audio device); the section boundaries and labels were not checked by ear; the macOS application was built but not started; file dialogs for packages, the install script, rights of non-admins for stem actions, the Raspberry Pi and memory use were not checked. Original and stems are decoded by different decoders (analysis: ffmpeg); a small offset between them for MP3 originals is possible and unmeasured.

## Four or six stems with Demucs on OpenVINO (2026-11-28)

Environment: macOS, Apple M3, 8 GB; OpenVINO 2026.4.1, Intel's conversion of Demucs v4 at revision `efb3d2bc`.

- OpenVINO computes the converted model's 1-D transposed convolutions wrongly on this machine (reproduced with a single operation, about -3 dB against PyTorch; the 2-D form agrees to more than 128 dB). The analysis program rewrites them.
- With the rewrite, four stems of a 30 s excerpt agree with the original `htdemucs` in PyTorch to 39–48 dB per stem.
- Installed with `install.sh` into an empty directory; one 194.6 s song split into four stems (54 s) and six (58 s), peak memory footprint 4.6 and 5.2 GB; region detection ran on the six stems.
- Rust workspace tests and Clippy, Flutter analysis and tests passed.

Limits: nothing was heard; the six-stem model was not compared with the original (on this song its piano and "other" stems are nearly silent); the choice at "Split" was exercised in a widget test, not in a running app; Intel processors, Linux and the macOS application were not checked.

## RoFormer models and memory guard (2026-11-28)

Environment: as above; openmirlab `bs-roformer-infer` e3ad851 and `melband-roformer-infer` 02099e6, CPU.

- `bs4`, `sw6`, `mel4` and `vocals` load without missing or unexpected weights and split a 60 s excerpt through the installed program; `bs4` and `vocals` took about 105 s, `mel4` 264 s.
- `mel4` first gave wrong stems: its `skip_connection` setting was dropped silently. With the connections added, settings the network does not know are refused.
- Vocals, drums and bass of the RoFormer stems agree with Demucs to 11–16 dB (a plausibility check, not a quality measure).
- The guard killed a test program past its limit and two model runs when macOS reported critical memory pressure (full-length chunks; the program now uses at most 8 s, 4 s for `mel4`). With a 5 GB limit all four models finished.
- Rust Clippy, Flutter analysis and tests passed; in the full Rust test run `repeated_failures_delay_even_the_right_password` has failed, and passes when run with only its file.

Limits: nothing was heard; no full song with a RoFormer model; memory of the RoFormer runs was not recorded for the whole run; the Split menu was exercised in a widget test only.

## Several stem sets per recording (2026-11-28)

Environment: as above; debug server on a throwaway data directory, release web build in the built-in browser.

- Rust workspace tests and Clippy, Flutter analysis and tests passed.
- The new migration, applied to a copy of a database with 3 stem sets, kept all rows without foreign-key violations.
- In the browser: split a 20 s excerpt with Demucs (4 stems), then with the vocals model; the Demucs entry was disabled for a second split; switched between the sets and deleted one, the other remained.

Limits: nothing was heard; switching during playback, a second client, and the macOS application were not checked.

## Splitting in the macOS application (2026-11-28)

Environment: macOS, Apple M3, 8 GB; release build of the application on an external disk; analysis program installed on the same disk and linked into the data directory.

- Migrating the application's own database kept its three stem sets as `imported`.
- A recording split with the six-stem BS-RoFormer (`sw6`) in the application got a second set with six stems, which became the selected one; the imported set with four stems stayed. The user reported that it worked.

Limits: nothing was reported about how the stems sound, switching between sets, creating regions or the package file dialogs; time and memory of the run were not measured.

## Transport bar (2026-11-28)

Environment: macOS; Flutter widget tests; Playwright with Chromium; web build checked by hand in an embedded browser.

- Flutter analysis and tests, and the browser tests (16, plus the reconnect test) passed. Two browser tests had to be adapted: the semantics layer of the volume slider, now on every page, covers the page, so the account menu is no longer operated by a real mouse click there; a real click on it without the accessibility layer worked.
- By hand: one row at 1400 and 1200 px, two rows at 1000 px, phone width with the bar above the navigation and its sheet; a tap in the overview moved the position.

Limits: nothing was heard; no touch device; dragging in the overview, “Original | Mix” with real stems and the macOS application were not checked by hand.

## Mix in the player (2026-11-29)

Environment: macOS; Flutter widget tests; Playwright with Chromium; web build checked by hand in an embedded browser with a test package of four stems (four copies of one recording).

- Flutter analysis and tests, and the browser tests (16, plus the reconnect test) passed.
- By hand: switching between “Playback” and “Mix”, dragging and clicking faders, muting, the mark on the hidden side, the hint while the original plays; 1400 × 850, 1200 × 750 and phone width.

Limits: nothing was heard (the stems were copies); no touch device; more than four stems only in widget tests.

## Stems page (2026-11-29)

Environment: as above, with the same test package of four stems.

- Flutter analysis and tests, and the browser tests (16, plus the reconnect test) passed.
- By hand: the page with its four lanes at 1400 × 850 and phone width (solo and mute above each waveform there), solo and mute, “Original” / “Mix” from the transport bar.

Limits: nothing was heard; splitting, creating regions, import and export were not run again by hand.

## Library actions (2026-11-29)

Environment: as above.

- Flutter analysis and tests, and the browser tests (16, plus the reconnect test) passed.
- By hand: “Play” starts the recording and the library stays; “Open in stems” loads another recording and shows its stems page.

Limits: nothing was heard; no touch device.

## Hint, navigation and volume panel (2026-11-29)

Environment: as above.

- Flutter analysis and tests, and the browser tests (16, plus the reconnect test) passed; the account menu is operated by a real mouse click again.
- By hand: without a loaded recording Player and Stems cannot be chosen; the volume panel at the right edge opens, follows a drag and closes with Escape.

Limits: tablet and phone widths were not looked at again; no touch device.

## Stem volume on the stems page (2026-11-29)

Environment: as above, with the test package of four stems.

- Flutter analysis and tests, and the browser tests (16, plus the reconnect test) passed.
- By hand: sliders in the lanes at 1400 × 850 and phone width; a click changed the volume of one stem.

Limits: nothing was heard; no touch device.

## Windows: server, analysis and parts of the application (2026-11-28)

Environment: Windows 11 Pro x64, Intel Core i9-14900HX, 32 GB; Rust 1.100.0 (MSVC), libclang 23.1.6, Flutter 3.50.1, Visual Studio Build Tools 2022; analysis on the CPU, installed with `install.py` into an empty directory. Test audio was synthesised (180 s: drums, bass, chords, melody) and silence.

- Rust workspace tests (449) and Clippy, Dart analysis and the Flutter tests (352) passed; the web app was built with `scripts/build-web.sh` in Git Bash.
- With the release library of the client core, loaded by a temporary Dart test: the embedded server started, opened the audio output (48 kHz), took uploads (also with a title of umlauts, quotes and `&%^`), found tempo (120.2 for 120 bpm), key and tuning, split the song with Demucs into four stems in 40 s with progress, and reported a web app to offer.
- Analysis program alone: four stems in 39 s with a peak of 3.6 GB committed (2.0 GB resident), six stems in 38 s with 3.7 GB. The stems add up to the recording (difference 23 dB below the signal, after Vorbis). The rewrite for Apple Silicon changes nothing on this processor. The memory guard stopped a process behind the environment's starter and left none. The RoFormer code ran with a tiny network of random weights.
- Headless server with the web app in the built-in browser, as guest and at volume 0: played a recording, switched to the stems, jumped; no late reads were logged.
- The new CMake step, built in a small project of its own, put the library and the web app next to the program with the `INSTALL` target; the single-instance code ended a second start.

Limits: the Windows application as a whole was not built (Developer Mode was off), so its window, file dialogs, clipboard, keyboard, network sharing and firewall question are unchecked. Nothing was heard. Finding the song structure was not run (its model was not downloaded), no RoFormer model was downloaded, and the CI job has not run. `install.py` and `download_roformer.py` have not run on macOS or Linux; `download_roformer.py` has not downloaded anything.

## Windows application (2026-11-29)

Environment: as above, Developer Mode on; release build of the application started with a data directory holding the installed analysis program; synthesised test audio, playback at volume 0.

- `flutter build windows` succeeded in release and debug, with the library of the client core next to the program and the web app in `web`.
- Started without any settings, it created its data directory, listened on a loopback port only, and a second start ended and brought the minimised window to the front.
- By hand: opened recordings through the file dialog (analysis found tempo and key), played, paused with the space bar, set the volume, split into four stems from the mixer (progress shown, no console window), switched to the stems, exported the package through the save dialog (four stems and manifest), opened the server settings and the account menu, added a region with an umlaut in its name. Closing the window ended the program; recordings and stems were there after the next start.
- Closing during a split: the processes of the analysis program ended within 8 s; no audio was left behind.
- Seen: after a restart the volume is 100 % again, as there is no system mixer to take it from.

Limits: nothing was heard. The network server (and with it the firewall question and HTTPS), the clipboard, importing a package, creating regions, a second machine and the application started from Explorer were not checked.

## Renderer of the Windows application (2026-11-29)

Environment: as above, Intel UHD and RTX 4080, 240 Hz display, window maximised (2560×1494); a temporary entry point of a profile build, mixer with six stem lanes, synthetic pointer drags of about 180 events per second.

- Default renderer (Impeller), dragging the playhead or a stem volume: 7.4 ms to rasterise a frame (a frame is due every 4.2 ms), about 133 frames per second, 3D engine of the graphics chip about 86 % busy.
- Impeller switched off (Skia): 1.3 ms, about 172 frames per second, keeping up with the events, about 55 % busy.
- The high-performance graphics chip with Impeller: 1.9 ms in the middle, up to 14 ms.

Limits: what reaches the screen was not measured, and the measurement used no real mouse; the release build with Skia was only seen to show the library. The user then reported that the sluggishness is gone.

## Windows application, reported by the user (2026-11-29)

The user listened to the Windows version and accessed it over plain HTTP, and reported both as tested. Environment: the same machine as above. Which device accessed it, what was played, and the firewall question were not recorded. HTTPS was not part of it.

## Analyzer without Python, Demucs (2026-11-30)

Environment: Windows 11 Pro x64, Intel Core i9-14900HX, 32 GB; release build, OpenVINO 2026.4.1 on the CPU; a real recording of 268 s (MP3, 48 kHz) and the same as 44.1 kHz WAV.

- Rust tests of the workspace passed.
- Split into four and six stems: same manifest as from the Python program, stems as long as the recording at its rate; 48 to 50 s and 2.2 to 2.4 GB (Python program: 56 s and 3.9 to 4.6 GB).
- Distance of the decoded Ogg stems from PyTorch with the original weights, 44.1 kHz input: audible stems 22 to 31 dB (Python program 21 to 31 dB). The two nearly silent stems of the six-stem model (below -80 dBFS) are further off than with Python (3 and 6 dB against 11 and 9 dB); without resampling the same, so it comes from the Vorbis encoder.
- Decoded and resampled input against ffmpeg, same length and no offset: MP3, WAV and Ogg at 48 kHz and FLAC at 96 kHz 60.3 to 64.2 dB, only just above the limit of 60 dB; below 18 kHz about 100 dB. AAC in M4A differs by what the decoders cut only: the decoder of the playback keeps 1024 priming samples before and 640 samples after what ffmpeg gives; between them both agree (127 dB, compared without resampling). The playback's decoder is the measure (ADR-018).
- Memory limit, missing model, unknown model and ending the watching process behave as intended.

Through a running headless server (release build, analyzer beside it, no Python installation, a test account, over its HTTP API): a recording as MP3 and as M4A was uploaded and split into four stems, the MP3 also into six; progress arrived, the sets were stored as long as the recording and exported; a model without a program (`sw6`) ended as failed; no analyzer process was left.

Limits: nothing was heard; macOS (CoreML) was neither built nor run, Linux not run; no run through the interface or the desktop application; graphs and recipes come from an export outside the repository.

## Delivery of the analyzer (2026-11-30)

Environment: as above; OpenVINO 2026.4.1 from Intel's release archives, checked against their sums.

- Windows: the folder of a release build of the application holds the analyzer, the graphs and six OpenVINO libraries (66 MB). Run from there with nothing but the system on the search path and models that held the original weights only, it assembled the weights and split into four and six stems (audible stems 22 to 31 dB below PyTorch after Ogg).
- Linux (WSL2, Ubuntu 26.04): with the libraries the script keeps (83 MB) and the shipped graphs, a trial program split with 62 to 99 dB below PyTorch; no dependency was missing.
- Rust tests and Clippy of the workspace and `cargo deny check` passed.

Limits: the application itself was not operated; the analyzer was not built on Linux, and neither the server release nor its installer was run; macOS is not covered; a machine without the Visual C++ runtime was not tried.

## Analyzer and server on Linux x64 (2026-11-30)

Environment: WSL2 with Ubuntu 26.04 on the Windows machine above; Rust 1.100.0, release build; OpenVINO 2026.4.1 from Intel's release.

- Server and analyzer built; 270 tests of the analyzer, server adapters and server passed.
- A folder put together as `scripts/build-release.sh` does for Linux x64, without the web app (117 MB). The server started from it, with nothing about Python or OpenVINO in its environment, split an MP3 into four and six stems and an M4A into four over its HTTP API (about 43 s each for 268 s of audio); the analyzer assembled the weights from the original files, no process was left.
- Audible stems of the MP3 21 to 31 dB below PyTorch after Ogg, as on Windows.

Limits: `scripts/build-release.sh` itself (needs Flutter for the web app) and the installer with its service were not run; WSL2 has no sound card; Linux without a virtual machine was not tried; nothing was heard.

## Server release on Linux and splitting in the web interface (2026-11-30)

Environment: WSL2 as above, Flutter 3.50.1; the web interface in an embedded browser on the Windows host.

- `scripts/build-release.sh` ran through and produced the server with the web app, the analyzer, graphs and OpenVINO (136 MB); no checked-in file changed.
- The server from that folder, with test data and a test account: an artificial recording of three minutes was split into four stems from the stems page; progress was shown, then the four lanes.
- Seen there: the split menu still offers models that are not installed, and “Create regions” is offered although nothing installed finds the song structure.

Limits: nothing was heard (no sound card); the installer and its service were not run; Linux without a virtual machine was not tried.

## Model management (2026-11-30)

Environment: Windows 11 Pro x64; release builds of server and analyzer with the shipped graphs and OpenVINO; the web interface in an embedded browser; a test account and an artificial recording of 20 s.

- Rust tests and Clippy of the workspace, `cargo deny check`, Flutter analysis and tests passed.
- Downloading, refusal of a wrong checksum and of a refusing source, cancelling, deleting and the rights (administrator only) were tested over HTTP through the client adapter, with a source of the test's own over plain HTTP.
- On the command line: the list, a download that was not agreed to (nothing was fetched) and deleting.
- In the web interface: without a model “Split” was disabled with the reason; the dialog showed both models with size, source and terms and asked before downloading; a weights file put into the data directory showed as installed, only that model was offered and splitting into four stems succeeded; deleting it in the dialog disabled “Split” again. “Create regions” was not offered.

From the original source, over HTTPS: a download of Demucs 6 was cancelled in the interface and left no file; Demucs 4 was downloaded there with progress, and “Split” became available without reloading after the dialog was closed; Demucs 6 was downloaded on the command line while the server ran, with progress, and the server offered it. Both files had the sums of the catalogue and split the recording into four and six stems.

Limits: the dialog was not tried on a phone or tablet; the desktop application was neither built nor operated; Linux, the Pi and macOS were not run; nothing was heard.

## Analyzer on macOS (2026-11-30)

Environment: macOS, Apple M3, 8 GB; release builds; ONNX Runtime 1.32.0 (library of Microsoft's Python package) with CoreML restricted to the CPU; a real recording of 268 s (44.1 kHz WAV).

- Analyzer tests and Clippy for the analyzer passed.
- Four and six stems: 66 to 75 s with the models on the internal disk (about 110 to 120 s on an external one), at most 2.0 GB resident; stems as long as the recording.
- Distance of the decoded Ogg stems from PyTorch with the original weights: audible stems 21 to 31 dB, as on Windows; the two nearly silent stems of the six-stem model 2 and 5 dB.
- A split that was killed left about 600 MB of compiled CoreML files in the temporary directory of the system. Fixed: they are kept beside the model; after killing a split nothing was left in the temporary directory, and the next run removed the folder.
- A headless server with the analyzer beside it split 30 s into four stems over its HTTP API (97 s, data on an external disk).
- The built application holds analyzer, graphs and ONNX Runtime, its signature verifies, and the analyzer ran from the bundle with an empty environment. The application, started with a data directory of the test, split 30 s into four stems from the stems page (under a minute) and showed the lanes.
- `scripts/fetch-onnxruntime.sh` fetched the package from PyPI, checked its sum and gave the same library as used above; the application built with it holds it, and its analyzer ran from the bundle.

Limits: nothing was heard; the model weights were put into the data directory, not downloaded in the application; the web interface was not used; the application was not tried on another Mac. It now requires macOS 14, as the library does; before 14 nothing was tried.

## Model management in the macOS application (2026-11-30)

Environment: macOS, Apple M3, 8 GB; release build of the application, started with a data directory of the test without any model.

- Operated by hand in the “Models” dialog: downloading Demucs 4 from the original source, cancelling a download and deleting a model behaved as expected, and “Split” was disabled without a model.
- Seen in the data directory afterwards: the downloaded weights have the sum of the catalogue, one recording was split into four stems, and no compiled CoreML files were left beside the model.

Limits: nothing was heard; the dialog was not looked at on a phone or tablet.

## Analyzer without Python, RoFormer (2026-12-01)

Environment: Windows 11, i9-14900HX, 30 GB; release build of the analyzer with ONNX Runtime 1.32.0 on the processor; published weights of `vocals`, `sw6` and `bs4`; a real recording (44.1 kHz stereo).

- Analyzer and workspace tests, Clippy and the test of the model dialog passed.
- The stems before encoding, compared with the Python analysis on the same samples: `vocals` over the whole recording of 268 s at least 122 dB below it; `sw6` over 40 s at least 116 dB for audible stems and 78 dB for nearly silent ones; `bs4` over 40 s at least 95 dB. The stems have the same length.
- Time and largest committed memory of the whole process tree: `vocals`, 268 s: 297 s, 6.2 GiB (Python 255 s, 4.9 GiB); `sw6`, 40 s: 68 s, 5.2 GiB (Python 60 s); `bs4`, 40 s: 62 s, 5.8 GiB (Python 61 s).
- The exported mask networks differ from PyTorch by at least 103 dB; all learned values of the graphs come from the original files.

Limits: ONNX Runtime was taken from a Python package installed before, not by `scripts/fetch-onnxruntime.sh`, whose new Windows and Linux parts were not run; neither the Windows application nor a server release was built; no download of these models by the product and no split through the server; Linux and macOS were not run; `mel4` has no graph; recordings longer than 268 s were not measured; nothing was heard.
- All graphs were remade so that no learned value of the weights files is left in them or in the constants. Demucs 4 and 6 give the same stems bit by bit as before; the RoFormer figures above are unchanged.

## Analyzer without Python, song structure (2026-12-01)

Environment: as for RoFormer above; the eight published folds; stems of the analyzer's own Demucs split, as Ogg files.

- From the same stem files the analyzer and the Python analysis found the same tempo, beats, downbeats and sections with their times and labels: four stems of a recording of 268 s (146 bpm, 643 beats, 161 downbeats, 14 sections) and six stems of 40 s (99 beats, 24 downbeats, 4 sections).
- Time and largest committed memory for the 268 s: analyzer 77 s and 1.9 GiB, Python 23 s and 3.3 GiB.
- The eight folds give one graph; all learned values come from the original files.
- Workspace tests (515), Clippy, Flutter analysis and Flutter tests (377) passed; `veltrunox-server models list` shows the model.

Limits: one recording; no download of the model by the product and no “Create regions” through the server or the interface; recordings longer than 268 s, machines with little memory, Linux and macOS were not run.

## Demucs on an NVIDIA card (2026-12-01)

Environment: as above, RTX 4080 laptop (12 GB), ONNX Runtime 1.32.0 built for CUDA and NVIDIA's libraries from a trial installed before, laid out in a folder `cuda` beside the analyzer; the recording of 268 s.

- Demucs 4: 18 s on the card, 48 s on the processor (OpenVINO); Demucs 6: 23 s and 45 s. Largest graphics memory 5.5 GB; committed memory of the process tree 7.4 to 7.5 GiB, resident 1.9 GiB at most.
- Stems from the card against those from the processor, before encoding: audible stems 67 to 80 dB below, nearly silent ones 56 and 59 dB.
- With no card visible, and with NVIDIA's libraries missing, the analyzer said so and split on the processor.

Limits: `scripts/fetch-cuda.sh` was not run, so its download and layout are untested; one card; a card with less memory, Linux and a split through the server were not tried.

## Windows build and analysis through the server (2026-12-01)

Environment: Windows 11 x64, the same machine. ONNX Runtime fetched with `scripts/fetch-onnxruntime.sh windows` (checksum passed), web app and Windows application built with it.

- The built application has `onnxruntime`, `openvino`, the graphs and the analyzer beside it. It started with an empty data directory and connected to its own server.
- A release build of the headless server with the analyzer and libraries from that application folder, on localhost with an empty data directory: `models download structure` fetched the eight files from the original source (checksums passed).
- Over HTTP: a recording of 268 s uploaded, its Demucs 4 stem package imported, regions created in 68 s. Analyzer and Python found the same tempo, beats, downbeats and sections from these stems; the 13 regions are those sections with their ends moved to the nearest downbeat.
- Over HTTP: a short excerpt split with `vocals` into `vocals` and `other` in 50 s. Its weights were placed in the data directory by hand, not downloaded.

Limits: the interface of the application was not operated, and no split or region was started from it; no download of a RoFormer or Demucs model through the product; the Linux package of ONNX Runtime and `scripts/fetch-cuda.sh` were not fetched or run; nothing listened to.

## mel4, bs4 and sw6 on Windows (2026-12-01)

Environment: Windows 11 x64, the same machine.

- `mel4` (published weights, checksum as in the catalogue): masks of the exported network 113.6 dB below PyTorch. On an excerpt of 40 s the stems of the analyzer lay 111 to 127 dB below those of the Python analysis; 35 s and 4.9 GiB against 34 s and 9.3 GiB. The whole recording of 268 s took 201 s and 5.4 GiB.
- `bs4` and `sw6` split a short excerpt through the server over HTTP (60 s and 66 s) and gave four and six stems. Their weights were placed in the data directory by hand.

Limits: the raw signals were written by a temporary change of the program; `mel4` was not run through the server and not downloaded by the product; nothing listened to.

## Linux: release, downloads and split (2026-12-01)

Environment: Ubuntu 26.04 in WSL2 on the same machine, the RTX 4080 visible to it.

- `scripts/build-release.sh host` ran, with `fetch-onnxruntime.sh linux` in it, and gave server, analyzer, graphs, OpenVINO and ONNX Runtime. `scripts/fetch-cuda.sh linux` ran (checksums passed); no library of the three folders was missing one it needs.
- The analyzer of the release split the recording of 268 s with Demucs 4: 19 s on the card (largest graphics memory 5.5 GB), 40 s on the processor with the folder `cuda` taken away.
- The server of the release downloaded the structure model from its original source.

Limits: the OpenVINO archive had been downloaded before; the release was not installed with `install.sh`; nothing listened to; no real Linux machine without WSL.

## Graphics card through the server, and the settings (2026-12-01)

Environment: as for Linux above; release builds of server and analyzer with an empty data directory; the Demucs 4 weights placed by hand.

- `models download cuda` fetched the eight packages (1562 MB, checksums passed) in 266 s and unpacked them to 2.4 GB.
- Over HTTP the recording of 268 s was split with Demucs 4 with the switch on in 18 s (largest graphics memory 5.5 GB) and with it off in 44 s (no graphics memory). Deleting the download left the card not ready.
- On Windows the web interface of a test server was looked at in a browser: the gear appears for the admin, the settings show “Graphics card” with the switch disabled while the libraries are missing, and “Models” with `mel4`.

Limits: the libraries were not downloaded by the product on Windows; the switch and the downloads were not operated in the interface; the desktop application was not operated.

## Pairing and sync between applications and a Raspberry Pi (2026-12-03)

Environment: Raspberry Pi (ARM64, Debian, service with HTTPS from its own certificate authority, release build with the embedded web app); Windows 11 application and macOS application, both built from `library-sync`; all three in one home network. Operated and reported by the user, except the network checks.

- The Windows application and the macOS application each paired with the Pi without a token or a certificate copied by hand: fingerprint compared, one admin sign-in at the Pi (whether found by "Search" or by address was not noted). Both compared and synced with the Pi one after the other.
- The browser on the Pi showed the section with the servers that synced with it and the switch "visible on the network"; the token dialog no longer offered the reach "Library sync".
- The Windows application also paired with the macOS application (server shared) and synced once. Later the same peer reported "not reachable" (connection refused). Checked from Windows: the Mac answered on port 8080 over IPv4 and refused over IPv6, while Windows resolved `ABxMac.local` alternately to IPv4, IPv6 only or not at all. Cause: the shared server of a desktop application listened on IPv4 only. After the fix (listening on both) and a new macOS build the Windows application synced with the Mac again.

Limits: no figures of the preview or the transferred data were recorded; a change made on one application was not followed through both syncs in this record; the Windows firewall prompt and networks that block multicast were not tried; "Pair again" with the Pi's own authority still shows the fingerprint again.
