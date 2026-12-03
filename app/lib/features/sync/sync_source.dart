import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../shared_ui/server_reason.dart';
import 'sync_models.dart';

/// Why a request about the sync failed, as the interface shows it.
class SyncFailure implements Exception {
  const SyncFailure(this.reason);

  final ServerReason reason;
}

/// Port: the library sync of the server with its peers. Failures are
/// [SyncFailure]s.
abstract interface class SyncSource {
  Future<List<SyncPeer>> peers();

  /// Forgets the peer and the state kept for it; its token on the peer stays.
  Future<void> removePeer(int id);

  /// Asks the peer how it can be used now.
  Future<PeerCheck> checkPeer(int id);

  /// Accepts the authority the peer offers now, after the person compared
  /// [fingerprint].
  Future<SyncPeer> trustPeer(int id, String fingerprint);

  /// Looks for servers on the local network; takes a few seconds.
  Future<List<FoundServer>> search();

  /// Asks a server who it is and how it can be trusted, before pairing.
  Future<ProbedServer> probe(String url);

  /// Pairs by an admin sign-in and keeps the server as a peer; a peer paired
  /// before keeps its sync state.
  Future<SyncPeer> pair(PairRequest request);

  Future<NetworkVisibility> visibility();

  Future<NetworkVisibility> setVisibility(bool visible);

  /// Reads both libraries and keeps what a sync with the peer would do.
  Future<SyncPreview> makePreview(int peerId);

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
