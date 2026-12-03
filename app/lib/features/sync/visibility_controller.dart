import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../shared_ui/server_reason.dart';
import 'sync_models.dart';
import 'sync_source.dart';

final visibilityProvider =
    AsyncNotifierProvider.autoDispose<VisibilityController, NetworkVisibility>(
      VisibilityController.new,
    );

/// Whether this server announces itself on the local network.
class VisibilityController extends AsyncNotifier<NetworkVisibility> {
  SyncSource get _source => ref.read(syncSourceProvider);

  @override
  Future<NetworkVisibility> build() => _source.visibility();

  /// `null` once the server answered, else why not; the switch then stays as
  /// it was.
  Future<ServerReason?> set(bool visible) async {
    try {
      final answered = await _source.setVisibility(visible);
      if (ref.mounted) state = AsyncData(answered);
      return null;
    } on SyncFailure catch (error) {
      return error.reason;
    }
  }
}
