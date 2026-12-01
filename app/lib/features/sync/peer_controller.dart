import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../shared_ui/server_reason.dart';
import 'sync_models.dart';
import 'sync_source.dart';

final peerProvider =
    AsyncNotifierProvider.autoDispose<PeerController, SyncPeer?>(
      PeerController.new,
    );

/// The other server of this server, while somebody looks at the settings.
class PeerController extends AsyncNotifier<SyncPeer?> {
  SyncSource get _source => ref.read(syncSourceProvider);

  @override
  Future<SyncPeer?> build() => _source.peer();

  /// `null` once the other server answered and was kept, else why not.
  Future<ServerReason?> save(SyncPeerSetup setup) =>
      _request(() => _source.setPeer(setup));

  Future<ServerReason?> remove() => _request(_source.clearPeer);

  Future<ServerReason?> _request(Future<void> Function() request) async {
    try {
      await request();
    } on SyncFailure catch (error) {
      return error.reason;
    }
    if (ref.mounted) state = await AsyncValue.guard(_source.peer);
    return null;
  }
}
