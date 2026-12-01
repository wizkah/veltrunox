import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../shared_ui/server_reason.dart';
import 'model_models.dart';
import 'models_source.dart';

/// Whether the server can download models at all, asked only for somebody who
/// may manage them.
final modelsOfferedProvider = FutureProvider.autoDispose.family<bool, bool>((
  ref,
  mayManage,
) async {
  if (!mayManage) return false;
  try {
    return (await ref.watch(modelsSourceProvider).list()).available;
  } on ModelsFailure {
    return false;
  }
});

/// Whether the server's machine has a graphics card that can be switched, asked
/// only for somebody who may manage the models.
final graphicsCardOfferedProvider = FutureProvider.autoDispose
    .family<bool, bool>((ref, mayManage) async {
      if (!mayManage) return false;
      try {
        return (await ref.watch(modelsSourceProvider).list()).graphicsCard !=
            null;
      } on ModelsFailure {
        return false;
      }
    });

final modelsProvider =
    AsyncNotifierProvider.autoDispose<ModelsController, ModelList>(
      ModelsController.new,
    );

/// The models of the server while somebody looks at them. The list is read
/// again at a steady pace, so it shows the progress of downloads, also of
/// those somebody else started.
class ModelsController extends AsyncNotifier<ModelList> {
  static const pace = Duration(seconds: 1);

  bool _reading = false;

  ModelsSource get _source => ref.read(modelsSourceProvider);

  @override
  Future<ModelList> build() {
    final timer = Timer.periodic(pace, (_) => _reload());
    ref.onDispose(timer.cancel);
    return _source.list();
  }

  /// `null` if the server took the request, else why not.
  Future<ServerReason?> download(String id) =>
      _request(() => _source.download(id));

  Future<ServerReason?> cancel(String id) => _request(() => _source.cancel(id));

  Future<ServerReason?> delete(String id) => _request(() => _source.delete(id));

  Future<ServerReason?> useGraphicsCard(bool enabled) =>
      _request(() => _source.useGraphicsCard(enabled));

  Future<ServerReason?> _request(Future<void> Function() request) async {
    ServerReason? failure;
    try {
      await request();
    } on ModelsFailure catch (error) {
      failure = error.reason;
    }
    if (ref.mounted) await _reload();
    return failure;
  }

  Future<void> _reload() async {
    if (_reading) return;
    _reading = true;
    final read = await AsyncValue.guard(_source.list);
    _reading = false;
    // A failed read keeps the list that is shown.
    if (ref.mounted && !read.hasError) state = read;
  }
}
