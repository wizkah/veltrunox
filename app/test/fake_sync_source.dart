import 'package:veltrunox_app/features/sync/sync_models.dart';
import 'package:veltrunox_app/features/sync/sync_source.dart';
import 'package:veltrunox_app/shared_ui/server_reason.dart';

/// The sync of a server with its peers, in memory; a test scripts what it
/// answers and reads what it was asked. Passwords are never recorded.
class FakeSyncSource implements SyncSource {
  FakeSyncSource({
    List<SyncPeer> peers = const [],
    SyncPreview? preview,
    List<SyncCounterpart> counterparts = const [],
    this.found = const [],
    Map<String, ProbedServer> probes = const {},
    this.visibilityNow = const NetworkVisibility(
      visible: true,
      announced: true,
    ),
  }) : previewNow = preview ?? emptyPreview,
       peersNow = [...peers],
       probes = {...probes},
       counterpartsNow = [...counterparts];

  static const emptyPreview = SyncPreview(
    peerName: 'Pi',
    firstSync: false,
    clockOffsetMs: 0,
    clockLarge: false,
    unchanged: 2,
    removalsHere: 0,
    removalsOnPeer: 0,
    undecided: 0,
    entries: [],
  );

  final List<SyncPeer> peersNow;
  SyncPreview previewNow;
  final List<SyncCounterpart> counterpartsNow;
  List<FoundServer> found;

  /// What a server says about itself, by the address asked; any other
  /// address is not reachable.
  final Map<String, ProbedServer> probes;

  /// How each peer answers its check; a peer not listed is ready.
  final Map<int, PeerCheck> checks = {};
  NetworkVisibility visibilityNow;
  final calls = <String>[];

  /// Whether the last pairing was given a password.
  bool passwordGiven = false;

  /// Makes the next request that can fail, fail.
  ServerReason? failure;

  /// What the status says after each start, one answer per poll; the last
  /// one stays.
  List<SyncStatus> statuses = const [];
  var _polls = 0;
  var _started = false;

  /// A sync was started before, by another window or an earlier start.
  bool startedElsewhere = false;

  void _maybeFail() {
    final reason = failure;
    if (reason != null) {
      failure = null;
      throw SyncFailure(reason);
    }
  }

  @override
  Future<List<SyncPeer>> peers() async {
    calls.add('peers');
    return List.of(peersNow);
  }

  @override
  Future<void> removePeer(int id) async {
    calls.add('removePeer $id');
    _maybeFail();
    peersNow.removeWhere((peer) => peer.id == id);
  }

  @override
  Future<PeerCheck> checkPeer(int id) async {
    calls.add('checkPeer $id');
    return checks[id] ?? const PeerCheck(PeerCondition.ready);
  }

  @override
  Future<SyncPeer> trustPeer(int id, String fingerprint) async {
    calls.add('trustPeer $id $fingerprint');
    _maybeFail();
    checks.remove(id);
    return peersNow.firstWhere((peer) => peer.id == id);
  }

  @override
  Future<List<FoundServer>> search() async {
    calls.add('search');
    _maybeFail();
    return List.of(found);
  }

  @override
  Future<ProbedServer> probe(String url) async {
    calls.add('probe $url');
    _maybeFail();
    final server = probes[url];
    if (server == null) {
      throw const SyncFailure(ServerReason('peer_unreachable'));
    }
    return server;
  }

  @override
  Future<SyncPeer> pair(PairRequest request) async {
    calls.add(
      'pair ${request.url} ${request.userName} ${request.fingerprint} '
      '${request.allowPlain}',
    );
    passwordGiven = request.password.isNotEmpty;
    _maybeFail();
    final server = probes.values.firstWhere((s) => s.url == request.url);
    final known = peersNow.indexWhere((peer) => peer.url == request.url);
    final peer = SyncPeer(
      id: known >= 0 ? peersNow[known].id : peersNow.length + 10,
      name: server.name,
      url: server.url,
      hasCertificate: request.fingerprint != null,
      allowPlain: request.allowPlain,
      lastSyncMs: known >= 0 ? peersNow[known].lastSyncMs : null,
    );
    if (known >= 0) {
      peersNow[known] = peer;
    } else {
      peersNow.add(peer);
    }
    checks.remove(peer.id);
    return peer;
  }

  @override
  Future<NetworkVisibility> visibility() async {
    calls.add('visibility');
    return visibilityNow;
  }

  @override
  Future<NetworkVisibility> setVisibility(bool visible) async {
    calls.add('setVisibility $visible');
    _maybeFail();
    visibilityNow = NetworkVisibility(
      visible: visible,
      announced: visible,
      fingerprint: visibilityNow.fingerprint,
    );
    return visibilityNow;
  }

  @override
  Future<SyncPreview> makePreview(int peerId) async {
    calls.add('makePreview $peerId');
    _maybeFail();
    return previewNow;
  }

  @override
  Future<SyncPreview> decide(List<SyncChoice> choices) async {
    calls.add(
      'decide ${choices.map((c) => '${c.kind.name}:${c.uid}:${c.side.name}').join(',')}',
    );
    _maybeFail();
    var undecided = previewNow.undecided;
    final entries = [
      for (final entry in previewNow.entries)
        PreviewEntry(
          hash: entry.hash,
          title: entry.title,
          kind: entry.kind,
          toPeer: entry.toPeer,
          fromPeer: entry.fromPeer,
          stemSetsDiffer: entry.stemSetsDiffer,
          conflicts: [
            for (final conflict in entry.conflicts)
              if (!conflict.isDecided &&
                  choices.any(
                    (c) => c.hash == entry.hash && c.uid == conflict.uid,
                  ))
                _decided(conflict, choices, entry.hash, () => undecided--)
              else
                conflict,
          ],
        ),
    ];
    previewNow = SyncPreview(
      peerName: previewNow.peerName,
      firstSync: previewNow.firstSync,
      clockOffsetMs: previewNow.clockOffsetMs,
      clockLarge: previewNow.clockLarge,
      unchanged: previewNow.unchanged,
      removalsHere: previewNow.removalsHere,
      removalsOnPeer: previewNow.removalsOnPeer,
      undecided: undecided,
      entries: entries,
    );
    return previewNow;
  }

  static SyncConflict _decided(
    SyncConflict conflict,
    List<SyncChoice> choices,
    String hash,
    void Function() decided,
  ) {
    decided();
    final choice = choices.firstWhere(
      (c) => c.hash == hash && c.uid == conflict.uid,
    );
    return SyncConflict(
      kind: conflict.kind,
      uid: conflict.uid,
      local: conflict.local,
      remote: conflict.remote,
      localChangedMs: conflict.localChangedMs,
      remoteChangedMs: conflict.remoteChangedMs,
      preselected: conflict.preselected,
      chosen: choice.side,
    );
  }

  @override
  Future<void> start() async {
    calls.add('start');
    _maybeFail();
    _started = true;
    _polls = 0;
  }

  @override
  Future<SyncStatus> status() async {
    calls.add('status');
    if (!(_started || startedElsewhere) || statuses.isEmpty) {
      return const SyncStatus();
    }
    final index = _polls < statuses.length ? _polls : statuses.length - 1;
    _polls++;
    return statuses[index];
  }

  @override
  Future<void> cancel() async {
    calls.add('cancel');
  }

  @override
  Future<List<SyncCounterpart>> counterparts() async {
    calls.add('counterparts');
    return List.of(counterpartsNow);
  }

  @override
  Future<void> forgetCounterpart(String instanceId) async {
    calls.add('forget $instanceId');
    counterpartsNow.removeWhere((c) => c.instanceId == instanceId);
  }
}
