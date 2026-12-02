# ADR-019 – Library sync between two servers

**Status:** Accepted, amended by ADR-020 (peers are found and paired instead of set up by hand; several peers; only the desktop application starts a sync)  
**Date:** 2026-12-01

## Context

The owner runs two servers with separate libraries: the desktop application on Windows (its built-in server) and the headless server on a Raspberry Pi. Recordings, bookmarks, playback settings and stem sets are edited on both sides, and both sides shall end up with the same library without copying files by hand.

What the stores offer today:

- A recording is identified locally by an integer id, which differs between servers. Its content hash (SHA-256, unique) is the same everywhere.
- Labels and regions have local ids (never reused) and a per-item version counter. Counters of two servers cannot be compared. No timestamps exist.
- Playback settings (speed, tuning, key) are columns of the recording and have no change time. Analysis values are results of a server's own analyzer.
- A stem set is identified by recording and source (model or imported), carries its analysis, and can already be written to and read from a ZIP package that is matched to a recording by its content (ADR-015).
- A deleted recording leaves no trace.
- API tokens are limited to reading or to reading and editing bookmarks (ADR-013); they never upload or delete.

## Decision

**Model.** Two-way merge between a *local* server and one configured *peer* (ADR-020: one of several peers, one at a time). Either server can be the initiator (ADR-020: the protocol stays symmetric, but only the desktop application starts a sync); the initiator reads the peer's state through the peer's HTTP API, decides what changes where, and applies its own part directly and the peer's part through the API. The peer needs no knowledge of the initiator. The merge is a three-way merge against a stored *base*, so that "changed on one side" can be told from "missing on one side".

**What is synced.**
- Recordings, matched by content hash. A recording missing on one side is transferred with its audio file, title and playback settings.
- Labels and regions, matched by a stable `uid` (see below).
- Playback settings of a recording and the selection and mix of its stem set.
- Stem sets, matched by (content hash, source), as the packages of ADR-015. A set that exists on one side only is transferred. Two sets of the same source that differ are not synced: both stay as they are and the preview lists them as "differs, not synced". The selection and mix follow a set only when the set itself is transferred.
- Not synced: users, sessions, tokens, server settings, the running playback state, analysis values and waveform peaks (each server derives them from the audio; a stem set carries its own analysis because it is part of the package).

**Identity and change tracking (new data).**
- Every label and region gets a `uid` (random 128-bit, assigned on creation, kept when it is edited, moved or sent through an export). Existing rows get one by a migration. Per-server integer ids and versions stay as they are; `uid` is only the key between servers. Import and export of bookmarks (ADR-013) carry it as an optional field.
- A recording's playback settings (speed, tuning, key, the mix and the selection of its stem set) get a change time (server clock, milliseconds), set by the store whenever one of them actually changes. It only decides a conflict between two changed values and is never shown as an authority on what happened first. Stem sets need none, because sets of one source that differ are not reconciled.
- A label or region gets a change time of its own as well (set when it is made or edited), because two edits of the same bookmark can only be decided by time. A title has none: two different titles are always left to the person.
- The store keeps this bookkeeping itself (identifiers, change times and tombstones are written by triggers of the schema), so that no write path can miss it.
- *Tombstones*: a deleted recording leaves its hash and deletion time, a deleted label or region its `uid` and recording hash, a deleted stem set its (hash, source). A tombstone is kept as long as it may still be needed: until every counterpart this server knows has completed a sync after the deletion. Known counterparts are the configured peer and every server that has synced with this one (identified by an instance id that each server creates once and sends with its sync requests). A counterpart that never comes back therefore keeps the tombstones until an admin removes it from the list of known counterparts; removing a configured peer forgets it.
- *Base*: per peer and recording, the state after the last successful sync (bookmark `uid`s with their content, settings, stem set identities). It lives in the initiator's database and is replaced only when a recording's sync completes.

**Clocks.** Change times come from the clock of the server that made the change. The initiator therefore measures the peer's clock while it fetches the manifest: the peer reports its time, the initiator takes the middle of the request's round trip as the reference, and the difference is the offset. Peer change times are converted to the initiator's clock with it before they are compared. The uncertainty is half the round trip, but at least two seconds. Two conflicting changes whose converted times differ by less than the uncertainty are not decided by time: the conflict is marked undecided, nothing is applied for it until the person picks a side in the preview, and a run without a choice leaves both values as they are. An offset above one minute is shown as a warning in the preview, since it makes all time-based outcomes less reliable, but does not stop the run. The offset is measured anew for each preview and each apply.

**Merge rules** (pure, synchronous, in the shared domain; testable without network). The merge needs each side's change times only to choose between two changed values and, where no base exists, to tell whether an item changed after its deletion on the other side; an item with an unknown time counts as old there and as undecidable in a conflict. Where the base exists it decides, and tombstones add nothing. Where it does not exist because the other server was the one that ran the previous sync, the tombstone does.
- *First sync with a peer* has no base: nothing is deleted on either side. Items present on one side only are added to the other; recordings whose settings differ are conflicts.
- An item present on one side only: added to the other if it is not in the base; deleted on the side that still has it if it is in the base (the other side deleted it) and unchanged since.
- Changed on one side only: taken over.
- Changed on both sides to the same value: nothing to do. To different values: the later change time wins, and the result is listed as a conflict in the preview and the report. A change against a deletion keeps the changed item and cancels the deletion.
- Recording deleted on one side and untouched on the other since the base: deleted on both. Touched (bookmark added, settings or stems changed) after the base: the deletion is cancelled and the recording returns.
- Stem sets of the same source that differ: left alone and reported (see above).
- Every conflict has a default outcome (the later converted change time) that the person can reverse per conflict in the preview, except undecided ones, which have no default.

**Run.**
1. *Preview* (always first, like the bookmark import): the initiator fetches the peer's manifest, computes the plan and shows additions, changes, deletions and conflicts per recording, with the amount of data to transfer. Nothing is written.
2. *Apply*: per recording, one step at a time; audio and packages first, then bookmarks and settings, then deletions. Writes to the peer use the version checks that exist (a mismatch means the item changed during the sync and is reported, not overwritten). The base of a recording is stored after both sides accepted its changes. An interrupted run leaves a consistent library: a recording is either synced or still as before, and the next run continues.
3. *Report*: result per recording, conflicts, errors.

Transfers stream audio and packages, check the SHA-256 of what arrived against the manifest, and write to a temporary name before the rename into the store (ADR-004). Large files are sent in one request each; resuming a partly sent file is not part of this ADR.

**Peer API.** Under `/api/v1/sync/` on the peer: manifest (recordings with hash, title, settings and change time, bookmark `uid`s with content, stem set summaries, tombstones), audio by hash (read, and write for a missing hash), stem package by (hash, source) (read and write), and the apply operations for bookmarks, settings and deletions (all-or-nothing per recording, with expected versions). Every operation checks the capability of its caller on the server like any other endpoint.

**Access.** A new API-token scope `Sync` (ADR-013) carries the capabilities to read, edit bookmarks, upload and manage recordings; it never carries user administration or model management. An admin signed in with a password creates it on the peer, as for other tokens; other users cannot, because a token never exceeds its owner's rights. The initiator stores the peer's address and token in its own settings, never in logs or in an exported configuration. Transport follows ADR-008: sync with a peer outside a trusted network requires HTTPS with a certificate the initiator trusts (the peer's CA can be given for a peer, as the MCP program does). *Superseded by ADR-020:* the token is made by the pairing with an admin sign-in, and the peer's certificate authority is accepted by its fingerprint, not given by hand.

**Start.** By hand, from a section of the settings of the application and the web interface (admin and the local owner of the desktop application only): set up the peer, preview, apply. *Superseded by ADR-020:* only the desktop application sets up peers and starts a sync; the web interface of a headless server lists the servers that have synced with it. Automatic or scheduled runs are a later step, not part of this ADR. The behaviour is described in the design specification.

## Alternatives considered

- Copying the data directory or SQLite files with rsync over SSH: bypasses the validation rules, and integer ids of the two databases do not match.
- Mirroring in one direction only: loses edits made on the replica, which the owner wants to keep.
- Last-write-wins on whole recordings: loses bookmarks added on both sides.
- A shared cloud service in the middle: against the product's premise.
- Tunnelling through SSH inside the program: needs an SSH client and key handling in the application; the HTTP API is reachable the same way as for the browser, and an SSH tunnel remains possible outside the program.
- Version counters as the merge key: they are local to a server.
- Treating a rename or move of a bookmark as delete plus add: would duplicate it on the other side whenever both changed it.

## Consequences

- Migration: `uid` columns, change times, tombstone tables, sync base tables. Bookmark import/export gets the optional `uid`.
- New server application module (sync service with ports for the peer link and the base), pure merge operations in the domain, a peer client adapter, endpoints, a token scope, and bridge calls and interface later.
- Change times depend on the clocks of the two machines; the offset correction and the undecided state keep a clock difference from deciding a conflict silently.
- A peer must run a version that has the sync endpoints; the manifest carries a format version, and an older peer is refused with a clear message.
- Tombstones accumulate while a counterpart stays away; the settings list the known counterparts so that an admin can forget one.
- Differing stem sets of one source are never reconciled; the person resolves it by deleting one of them and syncing again.
- The desktop application so far has no mode to control another server (ADR-014); sync leaves that unchanged because it is a server-to-server operation of the built-in server.
- Architecture, requirements and the design specification are extended for sync together with this ADR.
