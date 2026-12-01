import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../shared_ui/server_reason.dart';
import 'sync_models.dart';
import 'sync_source.dart';

final counterpartsProvider =
    AsyncNotifierProvider.autoDispose<
      CounterpartsController,
      List<SyncCounterpart>
    >(CounterpartsController.new);

/// The servers that have synced with this one.
class CounterpartsController extends AsyncNotifier<List<SyncCounterpart>> {
  SyncSource get _source => ref.read(syncSourceProvider);

  @override
  Future<List<SyncCounterpart>> build() => _source.counterparts();

  /// Reads the list again, for example after a sync.
  Future<void> reload() async {
    final read = await AsyncValue.guard(_source.counterparts);
    if (ref.mounted && !read.hasError) state = read;
  }

  /// `null` once it is forgotten, else why not.
  Future<ServerReason?> forget(String instanceId) async {
    try {
      await _source.forgetCounterpart(instanceId);
    } on SyncFailure catch (error) {
      return error.reason;
    }
    await reload();
    return null;
  }
}
