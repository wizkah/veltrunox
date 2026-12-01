import 'package:veltrunox_app/features/sync/sync_models.dart';
import 'package:veltrunox_app/features/sync/sync_source.dart';
import 'package:veltrunox_app/shared_ui/server_reason.dart';

/// The sync of a server with its peer, in memory; a test scripts what it
/// answers and reads what it was asked.
class FakeSyncSource implements SyncSource {
  FakeSyncSource({
    this.peerNow,
    SyncPreview? preview,
    List<SyncCounterpart> counterparts = const [],
  }) : previewNow = preview ?? emptyPreview,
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

  SyncPeer? peerNow;
  SyncPreview previewNow;
  final List<SyncCounterpart> counterpartsNow;
  final calls = <String>[];

  /// Makes the next request about the peer or the preview fail.
  ServerReason? failure;

  /// What the status says after each start, one answer per poll; the last
  /// one stays.
  List<SyncStatus> statuses = const [];
  var _polls = 0;
  var _started = false;

  void _maybeFail() {
    final reason = failure;
    if (reason != null) {
      failure = null;
      throw SyncFailure(reason);
    }
  }

  @override
  Future<SyncPeer?> peer() async {
    calls.add('peer');
    return peerNow;
  }

  @override
  Future<void> setPeer(SyncPeerSetup setup) async {
    calls.add('setPeer ${setup.name} ${setup.url} ${setup.caPem != null}');
    _maybeFail();
    peerNow = SyncPeer(
      name: setup.name,
      url: setup.url,
      hasCertificate: setup.caPem != null,
    );
  }

  @override
  Future<void> clearPeer() async {
    calls.add('clearPeer');
    _maybeFail();
    peerNow = null;
  }

  @override
  Future<SyncPreview> makePreview() async {
    calls.add('makePreview');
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
    if (!_started || statuses.isEmpty) return const SyncStatus();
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
