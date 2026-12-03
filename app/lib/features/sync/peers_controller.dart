import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../shared_ui/server_reason.dart';
import 'sync_models.dart';
import 'sync_source.dart';

final peersProvider =
    AsyncNotifierProvider.autoDispose<PeersController, List<SyncPeer>>(
      PeersController.new,
    );

/// How each peer can be used now; asked once per peer while the list is open,
/// and again on request.
final peerCheckProvider = FutureProvider.autoDispose.family<PeerCheck, int>(
  (ref, id) => ref.read(syncSourceProvider).checkPeer(id),
);

/// The peers of this server, while somebody looks at the settings.
class PeersController extends AsyncNotifier<List<SyncPeer>> {
  SyncSource get _source => ref.read(syncSourceProvider);

  @override
  Future<List<SyncPeer>> build() => _source.peers();

  /// Reads the list again and asks every peer anew, for example after pairing.
  Future<void> reload() async {
    final read = await AsyncValue.guard(_source.peers);
    if (!ref.mounted) return;
    if (!read.hasError) state = read;
    ref.invalidate(peerCheckProvider);
  }

  /// `null` once it is forgotten, else why not.
  Future<ServerReason?> remove(int id) async {
    try {
      await _source.removePeer(id);
    } on SyncFailure catch (error) {
      return error.reason;
    }
    await reload();
    return null;
  }
}
