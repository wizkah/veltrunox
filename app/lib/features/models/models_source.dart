import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../shared_ui/server_reason.dart';
import 'model_models.dart';

/// Why a request about the models failed, as the interface shows it.
class ModelsFailure implements Exception {
  const ModelsFailure(this.reason);

  final ServerReason reason;
}

/// Port: the models of the analysis on the server. Failures are
/// [ModelsFailure]s.
abstract interface class ModelsSource {
  Future<ModelList> list();

  /// Starts a download; it shows in the list.
  Future<void> download(String id);

  Future<void> cancel(String id);

  Future<void> delete(String id);

  /// Whether the analysis uses the graphics card where it can.
  Future<void> useGraphicsCard(bool enabled);
}

/// Supplies the [ModelsSource]; overridden at the application root.
final modelsSourceProvider = Provider<ModelsSource>(
  (ref) => throw UnimplementedError('modelsSourceProvider must be overridden'),
);
