# Veltrunox – Architecture

**Status:** Draft  
**Version:** 0.1  
**Date:** 2026-11-21  
**Server:** Rust  
**Client:** Rust client core and Flutter user interface; browser (WebAssembly), macOS and Windows application

## 1. Core decisions

- A server holds recordings, bookmarks (labels and regions), users and the shared playback state. Clients connect to it over HTTP and a real-time channel. No cloud service.
- The server plays the audio (for example on the rehearsal-room speakers). Clients output no audio (in the desktop application, the server inside it does); they control and display the shared playback state in real time. The server is the single authority for that state and decides concurrent changes.
- The desktop application (macOS and Windows) is the Flutter interface and the server in one program and works without a network (ADR-014, ADR-017). Its interface reaches the built-in server like any client, over a loopback port; a separate endpoint for the network can be switched on and off.
- The separation and structure analysis runs in a program of its own, written in Rust and delivered with the application; no Python environment is needed. Its models are not delivered: the server downloads them from their original sources on an administrator's request and offers only installed ones (ADR-015, ADR-018).
- A server can sync its library with other servers, one at a time, over the other server's HTTP API: a three-way merge against the state of the last sync, always with a preview first, started by hand (ADR-019). The headless server (for example on a Raspberry Pi) is the library the desktop applications return to: they find it on the network (mDNS), pair with it by an admin sign-in and start every sync; the headless server only answers (ADR-020).
- LLMs read and edit bookmarks through a Model Context Protocol program that uses the server's HTTP API with an API token (ADR-013).
- Rust implements the server and the client core (application logic, protocol, state). Flutter implements only the user interface (ADR-001).
- Clean Architecture determines the direction of dependencies. IOSP separates domain decisions and operations from their coordination. IODA structures the code where it clarifies the flow of data (see Clean-Code).
- Event streams (playback position, remote changes, scrubbing) use `rxrust` where a stream is the natural model. Domain decisions stay synchronous and free of stream types.
- The GUI follows Recursive Separation of Concerns with feature-oriented component composition (ADR-002, `GUI-Architecture.md`).

## 2. Structure and dependencies

```mermaid
flowchart TB
    subgraph Client
        UI[Flutter UI features] --> BR[Bridge]
        BR --> CA[Client use cases]
        CA --> CD[Shared domain]
        CP[Client adapters] --> CA
    end
    subgraph Server
        EP[HTTP / real-time / upload endpoints] --> SA[Server use cases]
        SA --> CD2[Shared domain]
        SP[Storage / audio / analysis adapters] --> SA
    end
    CP -. HTTP / WebSocket .-> EP
    MCP[MCP program] -. HTTP .-> EP
    BR -. starts in the desktop application .-> SW[Server wiring]
    SW --> EP
    SW --> SP
```

Solid arrows show source-code dependencies. Use cases define the ports they need; adapters implement them. Runtime calls to the outside go through these ports. The shared domain is one crate used by both sides.

| Area | Responsibility |
|---|---|
| Domain core | Recording, label, region, stems and their mix, playback state, tempo and pitch values, roles and permissions, validation rules, time and position arithmetic, the merge of two libraries and its conflict rules (ADR-019) |
| Server application | Library management, upload and analysis workflow, bookmark editing, stem sets and analysis jobs, models of the analysis, library sync (discovery, pairing, peers, preview, apply, report), playback transport, user management, authorisation |
| Client application | Session and connection handling, local view state derived from the shared state, editing intents, waveform viewport logic |
| Inbound adapters | HTTP and WebSocket endpoints (server); Flutter bridge calls (client) |
| Outbound adapters | Persistence, file storage, audio decoding, time stretching, audio output, analysis, password hashing, HTTP/WebSocket client |
| Start-up modules | Load configuration, wire up concrete adapters, start services and background tasks |

Integrations coordinate operations and pass their results on. Rules such as "may this role change the region?" or "which playback rate results from a target tempo?" live in separately testable operations. Technical error handling and asynchronous coordination stay in the responsible flow; artificial micro-functions are not required.

### Rust layout

A Cargo workspace with the following boundaries (all crates exist; some are still thin):

| Crate / program | Content |
|---|---|
| `veltrunox-core` | Domain types and pure operations, shared by server and client |
| `veltrunox-protocol` | Versioned messages and encoding for HTTP and the real-time channel; no system access |
| `veltrunox-server-app` | Server use cases and their port traits; depends on `veltrunox-core` |
| `veltrunox-client-app` | Client use cases, session state and viewport logic and their port traits; depends on `veltrunox-core` |
| `veltrunox-server-adapters` | Persistence, file storage, audio decoding, time stretching, audio output, analysis, security, HTTP and WebSocket endpoints |
| `veltrunox-client-adapters` | HTTP and WebSocket client, platform integration |
| `veltrunox-server` | Server wiring as a library, used by the headless program and by the desktop application, and the headless entry point |
| `veltrunox-client-bridge` | Entry point of the client core; exposes a narrow API to Flutter (`flutter_rust_bridge`); on native targets it also runs the server of the desktop application (depends on `veltrunox-server`) |
| `veltrunox-analyzer` | The analysis program (ADR-018): splits a recording into a stem package; depends on `veltrunox-protocol` for the package format and on `veltrunox-server-adapters` for the decoder of the playback |
| `veltrunox-mcp` | Program for the Model Context Protocol over standard input and output; offers bookmark tools to an LLM through the HTTP API; depends on `veltrunox-protocol`, not on server crates |

Core and application crates import neither adapters nor UI, network, database or runtime types. Protocol types are translated into application commands at the entry point. Crates that must compile to WebAssembly avoid dependencies that do not support that target. Further crates are added only at an actual module or build boundary.

States are modelled with `enum`, identifiers with dedicated types and expected errors with `Result`. Traits sit at replacement and test boundaries. Asynchronous execution and bounded channels belong to the runtime; domain decisions stay synchronous. Time and randomness are supplied in a controllable way.

### Flutter layout

The Flutter project holds only presentation: feature folders (for example library, player, waveform, bookmarks, tuning, upload, administration), a small shared design system, and the generated bridge bindings. Features follow `GUI-Architecture.md`. The Flutter code depends on the bridge API, never on server endpoints or storage. This also holds in the desktop application, where server settings pass through the bridge.

## 3. Ports and adapters

| Port | Purpose / adapter |
|---|---|
| `RecordingRepository` | Store recordings, bookmarks and analysis results transactionally |
| `MediaStore` | Store and read audio files and derived data (waveform peaks) |
| `AudioDecoder` | Decode uploaded audio to samples for analysis and waveform generation |
| `TimeStretcher` | Change speed without changing pitch; shift pitch independently |
| `RecordingAnalyzer` | Determine reference tuning, key and tempo |
| `UserRepository` | Store users, roles and password hashes |
| `PasswordHasher` | Hash and verify passwords with a suitable algorithm |
| `SessionTokens` | Issue and verify authentication tokens |
| `StemRepository` | Store the stem sets of a recording, which one is selected, and its mix |
| `StemSeparator` | Run the analysis program that writes a stem package (ADR-015, ADR-018) |
| `SyncPeer` | Server side: read the manifest of the other server, stream recordings and stem packages to and from it, and apply changes there (ADR-019) |
| `SyncStateRepository` | Store the state of the last sync per peer, the known counterparts, the instance id and the tombstones of deletions |
| `PeerRepository` | Store the peers a server syncs with, by instance id: name, address, sync token, accepted certificate authority, consent to plain HTTP, time of the last sync (ADR-020) |
| `PeerDiscovery` | Announce this server on the local network (DNS-SD over mDNS) and list the servers found on request (ADR-020) |
| `PlaybackBroadcast` | Distribute the shared playback state and changes to connected clients |
| `Clock` | Controllable time source |
| `AudioOutput` | Server side: play processed samples on the server's audio device and set its volume |
| `ServerLink` | Client side: requests and real-time stream to the server |

## 4. Shared playback state

The server holds one playback state: current recording, position, run/pause, speed, tuning, key, play range, play mode and the output volume. The play range is the region being played; the play mode (to the end of the recording, to the end of the region, loop) decides what happens at its end (ADR-010). Speed, tuning and key are stored with the recording and restored when it is loaded; analysis results are never overwritten by them. The volume belongs to the room, not to a recording; the server applies it to the sound card's mixer or, without one, as gain (ADR-009). A recording with stems also has a selected stem set and a mix (stems on or off; volume, mute and solo per stem), stored with it; the server sums the stems before time stretching (ADR-015). Clients send intents (for example "seek", "play region", "set play mode", "set speed"). The server validates the permission and the intent, applies it, and publishes the new state to all clients. Clients render the published state and do not keep a divergent copy.

Scrubbing sends a throttled stream of position intents that all clients follow continuously; the server plays short audible pieces at the scrubbed position (ADR-011). Every update carries the complete state with a strictly increasing revision, so joining, reconnecting and lost messages need no separate catch-up. Position is transmitted as a reference point (position plus server time) so clients can extrapolate while playing.

## 5. Real-time and streams

`rxrust` observables model sequences of events at the edges of the client core: incoming server messages, throttled scrubbing input, position ticks, connection status. Operators such as throttle, debounce and distinct-until-changed belong to the flow, not to domain operations. A stream stays inside the component that owns it; other components receive explicit values or narrow handles. Requests with a single response use plain asynchronous calls.

## 6. Security

- Authentication with user name and password; the server stores only password hashes. Roles are admin, user and an optional guest. The guest role is a server setting that is off by default.
- In the desktop application the loopback endpoint accepts an owner token, made anew at each start, with all rights and no account. The network endpoint is separate, requires sign-in or guest access like the headless server and never accepts that token (ADR-014).
- API tokens carry at most the rights of their user, limited to reading or to reading and editing bookmarks (ADR-013).
- Only administrators download and delete models of the analysis; their terms are shown before the download (ADR-018).
- Only the local owner of the desktop application sets up peers and starts a sync; a headless server only answers syncs and lists the servers that have synced with it (ADR-020). The other server is reached with a sync token, an API token whose reach covers the library but never users or models (ADR-019). The initiator makes it during pairing with the user name and password of an admin of the peer, which it uses once and neither keeps nor logs; it keeps only the token, never in logs (ADR-020).
- Being found on the network grants no trust. A certificate the system does not trust is accepted only after the person has compared the fingerprint of the peer's certificate authority, which the peer offers publicly and shows in its settings and log; later connections are verified against the accepted authority, and a changed authority is refused. A wrong name and an untrusted authority are reported apart. Plain HTTP to a peer needs an explicit consent that is kept with the peer (ADR-020).
- Every action is authorised on the server. The user interface may hide actions, but it never grants them.
- Input is validated at system boundaries: uploads (format, size), messages, identifiers and ranges.
- Transport security (TLS) is required except for an explicitly documented local-network setup. Secrets never appear in logs.

## 7. Quality attributes

- Domain logic (time and pixel arithmetic, snapping, region rules, tempo and pitch calculations, permission decisions) is testable without network, audio or GUI.
- The server is a single process (in the desktop application, the application's own) with an embedded store; no external database service is required.
- The sync streams audio files and packages and never holds a whole recording in memory; an interrupted run leaves each recording either synced or as before (ADR-019).
- Audio output, time stretching and analysis must run in real time on the target hardware, including a Raspberry Pi. The separation and structure analysis is exempt: it runs only with installed models and enough memory, and not on Linux on ARM64 (ADR-018).
- Real-time latency and audio quality are measured; results and limits go to `docs/validation/`.
