# ADR-020 – Pairing and discovery of servers for the library sync

**Status:** Proposed  
**Date:** 2026-12-02  
**Amends:** ADR-019 (how a server gets to know its peer; one peer becomes several)

## Context

ADR-019 sets a peer up with an address, a token made on the peer, and, for a certificate authority of its own, the pasted text of that authority. That is safe and not usable: a person has to make a token on the peer, copy it, find and paste a certificate, and type an address that must match the certificate's names exactly. A wrong name and a missing authority produce the same refusal.

The intended use is a hub with spokes: the headless server (for example on a Raspberry Pi) is the library everyone returns to, and the desktop applications on one or more computers sync with it, one at a time. The server never starts a sync; a computer may sync with more than one server.

## Decision

**Who starts a sync.** The protocol stays symmetric, but the interface to set up peers and to start a sync exists only in the desktop application (its local owner). A headless server answers syncs and shows, in its settings, the servers that have synced with it, with the means to forget one (ADR-019).

**Discovery.** Servers announce themselves by DNS-SD (mDNS) as `_veltrunox._tcp.local.`, with the port and the text records `id` (instance id of ADR-019), `name`, `v` (version of the sync messages) and `tls` (`1` if the endpoint is HTTPS). A server announces itself while its network endpoint is on; a headless server therefore always, a desktop application while its server is shared. A setting "visible on the network", on by default, switches the announcement off. A server looks for others only when asked ("Search"), lists the ones it finds without itself, and lets the list expire. What is found gives an address and a name and nothing else: nobody is trusted by announcing. Entering an address by hand stays possible, for another subnet or a network that blocks multicast.

**Trust in the connection.** Connecting to a server for the first time:
- If the certificate is trusted by the system (a certificate from a public authority, ADR-008 mode `files`), nothing more is needed.
- If it is not, the initiator fetches the certificate authority of the server (`GET /api/v1/tls/ca`, public, available in mode `local-ca`) over a connection that is not yet verified and shows its name and SHA-256 fingerprint. The person accepts it or not. On acceptance the authority is kept for that peer, and every later connection is verified against it. The server shows the same fingerprint in its settings and in its log, so it can be compared. If the authority of a peer changes later, the connection is refused and the person is asked again, with a warning.
- A server with plain HTTP can be paired after an explicit, deliberate confirmation that the password and everything after it travel unencrypted; this is kept as a setting of that peer and shown whenever the peer is.
- A wrong name in the address and an untrusted authority are told apart in words.

**Pairing.** The person signs in at the peer with the user name and password of an admin of the peer. The initiator makes a sync token with that session (reach "library sync", named after the initiator), signs out again and keeps only the token; the password is neither kept nor logged. The token appears in the peer's list of tokens and can be revoked there; a revoked token makes the initiator ask for the pairing again. Nobody makes a sync token by hand any more, and nobody types or pastes a token or a certificate.

**Several peers.** A computer keeps any number of peers, each known by the instance id of the other server: name, address, token, kept authority, the plain-HTTP consent and the time of the last sync. One preview or run exists at a time on a server, for one peer. The state after the last sync and the known counterparts are kept per instance id already (ADR-019). The single peer of ADR-019 becomes the first entry of the list.

**Removed.** The manual entry of a token and of a certificate text, and the single-peer endpoint that took them.

## Alternatives considered

- A pairing code shown by the receiving server: no account needed, but a second way next to the accounts, and a desktop application would have to show codes; the admin sign-in uses what exists.
- Trusting whatever mDNS announces: a device on the network could pose as the library server.
- Pinning the leaf certificate: it is renewed automatically (ADR-008) and would break the pairing at each renewal; the authority stays.
- Announcing only on request: unreliable on networks that do not answer multicast queries and no gain in privacy on a small network.

## Consequences

- New: an mDNS announcer and browser (a crate such as `mdns-sd`), a public endpoint for the authority, a probe of a server's certificate, the pairing request, a table of peers and endpoints that name a peer, and a changed interface.
- On Windows the first use of mDNS may raise the firewall prompt; where multicast does not get through, the address is entered by hand.
- The first contact is protected by the person's comparison of the fingerprint, not by anything automatic. A person who accepts without comparing accepts the risk of a first contact over an untrusted network.
- The password of an admin of the peer passes through the initiating server once. Over plain HTTP that is in the clear, which is why it needs the deliberate confirmation.
- Architecture, requirements and the design specification need changes for this; they are made on the owner's instruction.
