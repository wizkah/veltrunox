/// A server this one syncs with. Its token is never shown.
class SyncPeer {
  const SyncPeer({
    required this.id,
    required this.name,
    required this.url,
    this.hasCertificate = false,
    this.allowPlain = false,
    this.lastSyncMs,
  });

  final int id;
  final String name;
  final String url;

  /// Its own certificate authority was accepted by comparing the fingerprint.
  final bool hasCertificate;

  /// Paired over plain HTTP: the connection is not encrypted.
  final bool allowPlain;

  /// `null` until a sync with it was completed.
  final int? lastSyncMs;
}

/// How a peer can be used now, as it answered a check.
enum PeerCondition {
  ready,
  unreachable,
  pairAgain,
  tooOld,
  certificateChanged,
  nameMismatch,
  otherServer,
}

class PeerCheck {
  const PeerCheck(this.condition, {this.detail});

  final PeerCondition condition;

  /// Why it is not reachable, in the words of the network.
  final String? detail;
}

/// A server found on the local network; being found says nothing about trust.
class FoundServer {
  const FoundServer({
    required this.instanceId,
    required this.name,
    required this.url,
  });

  final String instanceId;
  final String name;
  final String url;
}

/// How the connection to a server can be trusted.
enum ServerTransport {
  /// Plain HTTP: nothing is encrypted.
  plain,

  /// The system trusts its certificate; nothing to compare.
  systemTrusted,

  /// Its own certificate authority, to be compared by fingerprint.
  untrusted,
}

/// What a server said about itself before pairing.
class ProbedServer {
  const ProbedServer({
    required this.url,
    required this.instanceId,
    required this.name,
    required this.transport,
    this.authorityName,
    this.fingerprint,
  });

  /// The address as it will be kept, with its scheme.
  final String url;
  final String instanceId;
  final String name;
  final ServerTransport transport;

  /// Name and SHA-256 fingerprint of its certificate authority, where
  /// [transport] is [ServerTransport.untrusted].
  final String? authorityName;
  final String? fingerprint;
}

/// Pairing by the sign-in of an admin of the other server. The password is
/// only passed on, never kept.
class PairRequest {
  const PairRequest({
    required this.url,
    required this.userName,
    required this.password,
    this.fingerprint,
    this.allowPlain = false,
  });

  final String url;
  final String userName;
  final String password;

  /// The fingerprint the person compared, for an untrusted authority.
  final String? fingerprint;

  /// The person confirmed that the connection is not encrypted.
  final bool allowPlain;

  @override
  String toString() => 'PairRequest($url, $userName)';
}

/// Whether this server announces itself on the local network.
class NetworkVisibility {
  const NetworkVisibility({
    required this.visible,
    required this.announced,
    this.fingerprint,
  });

  /// The switch "visible on the network".
  final bool visible;

  /// It is announced right now (its network endpoint is on).
  final bool announced;

  /// SHA-256 of its certificate authority, to compare when pairing with it.
  final String? fingerprint;
}

enum SyncSide {
  /// This server.
  local,

  /// The other server.
  remote,
}

enum ConflictKind { title, settings, label, region }

/// Both servers changed the same thing differently.
class SyncConflict {
  const SyncConflict({
    required this.kind,
    required this.local,
    required this.remote,
    this.uid,
    this.localChangedMs,
    this.remoteChangedMs,
    this.preselected,
    this.chosen,
  });

  final ConflictKind kind;

  /// The `uid` of the label or region.
  final String? uid;

  /// The value on each server, in words.
  final String local;
  final String remote;
  final int? localChangedMs;
  final int? remoteChangedMs;

  /// The side with the clearly later change; none where the times cannot tell.
  final SyncSide? preselected;

  /// The side whose value wins; none while it is undecided.
  final SyncSide? chosen;

  bool get isDecided => chosen != null;
}

enum PreviewKind { toPeer, fromPeer, removedHere, removedOnPeer, changes }

/// What the sync would do with one recording.
class PreviewEntry {
  const PreviewEntry({
    required this.hash,
    required this.title,
    required this.kind,
    this.toPeer = 0,
    this.fromPeer = 0,
    this.conflicts = const [],
    this.stemSetsDiffer = const [],
  });

  final String hash;
  final String title;
  final PreviewKind kind;

  /// How many changes go to the other server, and how many come from it.
  final int toPeer;
  final int fromPeer;
  final List<SyncConflict> conflicts;

  /// Stem sets of one model that differ on the two servers and stay as they are.
  final List<String> stemSetsDiffer;
}

/// What a sync would do; nothing has been written.
class SyncPreview {
  const SyncPreview({
    required this.peerName,
    required this.firstSync,
    required this.clockOffsetMs,
    required this.clockLarge,
    required this.unchanged,
    required this.removalsHere,
    required this.removalsOnPeer,
    required this.undecided,
    required this.entries,
  });

  final String peerName;

  /// No sync with the other server was completed before; nothing is removed.
  final bool firstSync;
  final int clockOffsetMs;

  /// The clocks of the two servers differ by more than a minute.
  final bool clockLarge;

  /// Recordings that need nothing.
  final int unchanged;
  final int removalsHere;
  final int removalsOnPeer;

  /// Conflicts nobody has chosen a side for.
  final int undecided;
  final List<PreviewEntry> entries;

  int get removals => removalsHere + removalsOnPeer;

  /// Nothing to do on either server.
  bool get isEmpty => entries.isEmpty;
}

/// Which conflict of which recording, and the side that wins.
class SyncChoice {
  const SyncChoice({
    required this.hash,
    required this.kind,
    required this.side,
    this.uid,
  });

  final String hash;
  final ConflictKind kind;
  final String? uid;
  final SyncSide side;
}

enum ItemOutcome { done, skipped, failed }

class ItemReport {
  const ItemReport({
    required this.hash,
    required this.title,
    required this.outcome,
    this.reason,
  });

  final String hash;
  final String title;
  final ItemOutcome outcome;
  final String? reason;
}

class SyncReport {
  const SyncReport({
    required this.items,
    required this.cancelled,
    required this.completed,
    this.closingError,
  });

  final List<ItemReport> items;
  final bool cancelled;

  /// Every recording is done and the other server knows it.
  final bool completed;
  final String? closingError;
}

/// How far a running sync has come.
class SyncProgress {
  const SyncProgress({this.total = 0, this.done = 0, this.current});

  final int total;
  final int done;
  final String? current;
}

/// How the sync stands on the server.
class SyncStatus {
  const SyncStatus({
    this.running = false,
    this.progress = const SyncProgress(),
    this.hasPreview = false,
    this.hasLastRun = false,
    this.report,
    this.error,
  });

  final bool running;
  final SyncProgress progress;
  final bool hasPreview;

  /// Whether a run has ended since the last preview.
  final bool hasLastRun;
  final SyncReport? report;

  /// Why the last run ended without a report.
  final String? error;
}

/// A server that has synced with this one.
class SyncCounterpart {
  const SyncCounterpart({
    required this.instanceId,
    required this.name,
    required this.syncedUntilMs,
  });

  final String instanceId;
  final String name;

  /// Zero until a sync with it was completed.
  final int syncedUntilMs;

  bool get completed => syncedUntilMs > 0;
}
