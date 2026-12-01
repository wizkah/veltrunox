import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../shared_ui/server_reason.dart';
import 'sync_models.dart';

/// Why a request about the sync failed, as the interface shows it.
class SyncFailure implements Exception {
  const SyncFailure(this.reason);

  final ServerReason reason;
}

/// Port: the library sync of the server with its peer. Failures are
/// [SyncFailure]s.
abstract interface class SyncSource {
  Future<SyncPeer?> peer();

  /// Sets the other server up once it answers with the token.
  Future<void> setPeer(SyncPeerSetup setup);

  Future<void> clearPeer();

  /// Reads both libraries and keeps what a sync would do.
  Future<SyncPreview> makePreview();

  /// Decides conflicts of the kept preview; answers the preview as it is then.
  Future<SyncPreview> decide(List<SyncChoice> choices);

  Future<void> start();

  Future<SyncStatus> status();

  /// Stops the running sync after the recording it is at.
  Future<void> cancel();

  Future<List<SyncCounterpart>> counterparts();

  Future<void> forgetCounterpart(String instanceId);
}

/// Supplies the [SyncSource]; overridden at the application root.
final syncSourceProvider = Provider<SyncSource>(
  (ref) => throw UnimplementedError('syncSourceProvider must be overridden'),
);
