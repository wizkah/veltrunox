import '../features/sync/sync_models.dart';
import '../features/sync/sync_source.dart';
import '../shared_ui/server_reason.dart';
import 'generated/api.dart' as rust;
import 'generated/sync_api.dart' as rust_sync;
import 'server_reason_of.dart';

/// Adapter: the library sync through the Rust client core.
class BridgeSyncSource implements SyncSource {
  BridgeSyncSource({required this.serverUrl});

  final String serverUrl;

  @override
  Future<SyncPeer?> peer() => _reasoned(() async {
    final found = await rust_sync.syncPeer(serverUrl: serverUrl);
    return found == null
        ? null
        : SyncPeer(
            name: found.name,
            url: found.url,
            hasCertificate: found.hasCertificate,
          );
  });

  @override
  Future<void> setPeer(SyncPeerSetup setup) => _reasoned(
    () => rust_sync.syncSetPeer(
      serverUrl: serverUrl,
      setup: rust_sync.SyncPeerSetup(
        name: setup.name,
        url: setup.url,
        token: setup.token,
        caPem: setup.caPem,
      ),
    ),
  );

  @override
  Future<void> clearPeer() =>
      _reasoned(() => rust_sync.syncClearPeer(serverUrl: serverUrl));

  @override
  Future<SyncPreview> makePreview() => _reasoned(
    () async => _preview(await rust_sync.syncMakePreview(serverUrl: serverUrl)),
  );

  @override
  Future<SyncPreview> decide(List<SyncChoice> choices) => _reasoned(
    () async => _preview(
      await rust_sync.syncDecide(
        serverUrl: serverUrl,
        choices: [
          for (final choice in choices)
            rust_sync.SyncChoiceItem(
              hash: choice.hash,
              kind: _kindTo(choice.kind),
              uid: choice.uid,
              side: _sideTo(choice.side),
            ),
        ],
      ),
    ),
  );

  @override
  Future<void> start() =>
      _reasoned(() => rust_sync.syncStart(serverUrl: serverUrl));

  @override
  Future<SyncStatus> status() => _reasoned(() async {
    final found = await rust_sync.syncStatus(serverUrl: serverUrl);
    final report = found.report;
    return SyncStatus(
      running: found.running,
      progress: SyncProgress(
        total: found.total,
        done: found.done,
        current: found.current,
      ),
      hasPreview: found.hasPreview,
      hasLastRun: found.hasLastRun,
      report: report == null
          ? null
          : SyncReport(
              cancelled: report.cancelled,
              completed: report.completed,
              closingError: report.closingError,
              items: [
                for (final entry in report.entries)
                  ItemReport(
                    hash: entry.hash,
                    title: entry.title,
                    reason: entry.reason,
                    outcome: switch (entry.outcome) {
                      rust_sync.SyncItemOutcome.done => ItemOutcome.done,
                      rust_sync.SyncItemOutcome.skipped => ItemOutcome.skipped,
                      rust_sync.SyncItemOutcome.failed => ItemOutcome.failed,
                    },
                  ),
              ],
            ),
      error: found.error,
    );
  });

  @override
  Future<void> cancel() =>
      _reasoned(() => rust_sync.syncCancel(serverUrl: serverUrl));

  @override
  Future<List<SyncCounterpart>> counterparts() => _reasoned(() async {
    final found = await rust_sync.syncCounterparts(serverUrl: serverUrl);
    return [
      for (final item in found)
        SyncCounterpart(
          instanceId: item.instanceId,
          name: item.name,
          syncedUntilMs: item.syncedUntilMs.toInt(),
        ),
    ];
  });

  @override
  Future<void> forgetCounterpart(String instanceId) => _reasoned(
    () => rust_sync.syncForgetCounterpart(
      serverUrl: serverUrl,
      instanceId: instanceId,
    ),
  );

  static SyncPreview _preview(rust_sync.SyncPreviewItem item) => SyncPreview(
    peerName: item.peerName,
    firstSync: item.firstSync,
    clockOffsetMs: item.clockOffsetMs.toInt(),
    clockLarge: item.clockLarge,
    unchanged: item.unchanged,
    removalsHere: item.removalsHere,
    removalsOnPeer: item.removalsOnPeer,
    undecided: item.undecided,
    entries: [
      for (final entry in item.entries)
        PreviewEntry(
          hash: entry.hash,
          title: entry.title,
          kind: switch (entry.kind) {
            rust_sync.SyncPreviewKind.toPeer => PreviewKind.toPeer,
            rust_sync.SyncPreviewKind.fromPeer => PreviewKind.fromPeer,
            rust_sync.SyncPreviewKind.removedHere => PreviewKind.removedHere,
            rust_sync.SyncPreviewKind.removedOnPeer =>
              PreviewKind.removedOnPeer,
            rust_sync.SyncPreviewKind.changes => PreviewKind.changes,
          },
          toPeer: entry.toPeer,
          fromPeer: entry.fromPeer,
          stemSetsDiffer: entry.stemSetsDiffer,
          conflicts: [
            for (final conflict in entry.conflicts)
              SyncConflict(
                kind: _kindFrom(conflict.kind),
                uid: conflict.uid,
                local: conflict.local,
                remote: conflict.remote,
                localChangedMs: conflict.localChangedMs?.toInt(),
                remoteChangedMs: conflict.remoteChangedMs?.toInt(),
                preselected: _sideFrom(conflict.preselected),
                chosen: _sideFrom(conflict.chosen),
              ),
          ],
        ),
    ],
  );

  static SyncSide? _sideFrom(rust_sync.SyncSideChoice? side) => switch (side) {
    null => null,
    rust_sync.SyncSideChoice.local => SyncSide.local,
    rust_sync.SyncSideChoice.remote => SyncSide.remote,
  };

  static rust_sync.SyncSideChoice _sideTo(SyncSide side) => switch (side) {
    SyncSide.local => rust_sync.SyncSideChoice.local,
    SyncSide.remote => rust_sync.SyncSideChoice.remote,
  };

  static ConflictKind _kindFrom(rust_sync.SyncConflictKind kind) =>
      switch (kind) {
        rust_sync.SyncConflictKind.title => ConflictKind.title,
        rust_sync.SyncConflictKind.settings => ConflictKind.settings,
        rust_sync.SyncConflictKind.label => ConflictKind.label,
        rust_sync.SyncConflictKind.region => ConflictKind.region,
      };

  static rust_sync.SyncConflictKind _kindTo(ConflictKind kind) =>
      switch (kind) {
        ConflictKind.title => rust_sync.SyncConflictKind.title,
        ConflictKind.settings => rust_sync.SyncConflictKind.settings,
        ConflictKind.label => rust_sync.SyncConflictKind.label,
        ConflictKind.region => rust_sync.SyncConflictKind.region,
      };

  Future<T> _reasoned<T>(Future<T> Function() call) async {
    try {
      return await call();
    } on rust.RecordingActionError catch (error) {
      throw SyncFailure(switch (error) {
        rust.RecordingActionError_Refused(:final reason) => serverReasonOf(
          reason,
        ),
        rust.RecordingActionError_Failed(:final detail) => ServerReason.plain(
          detail,
        ),
      });
    } on Object catch (error) {
      throw SyncFailure(ServerReason.plain('$error'));
    }
  }
}
