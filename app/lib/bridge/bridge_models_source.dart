import '../features/models/model_models.dart';
import '../features/models/models_source.dart';
import '../shared_ui/server_reason.dart';
import 'generated/api.dart' as rust;
import 'server_reason_of.dart';

/// Adapter: the models of the analysis through the Rust client core.
class BridgeModelsSource implements ModelsSource {
  BridgeModelsSource({required this.serverUrl});

  final String serverUrl;

  @override
  Future<ModelList> list() => _reasoned(() async {
    final found = await rust.analysisModels(serverUrl: serverUrl);
    return ModelList(
      available: found.available,
      models: [for (final model in found.models) _model(model)],
      graphicsCard: found.hasGraphicsCard
          ? GraphicsCard(
              enabled: found.graphicsCardEnabled,
              ready: found.graphicsCardReady,
            )
          : null,
    );
  });

  @override
  Future<void> download(String id) =>
      _reasoned(() => rust.downloadModel(serverUrl: serverUrl, model: id));

  @override
  Future<void> cancel(String id) => _reasoned(
    () => rust.cancelModelDownload(serverUrl: serverUrl, model: id),
  );

  @override
  Future<void> delete(String id) =>
      _reasoned(() => rust.deleteModel(serverUrl: serverUrl, model: id));

  @override
  Future<void> useGraphicsCard(bool enabled) => _reasoned(
    () => rust.useGraphicsCard(serverUrl: serverUrl, enabled: enabled),
  );

  static AnalysisModel _model(rust.ModelItem model) => AnalysisModel(
    id: model.id,
    bytes: model.bytes.toInt(),
    source: model.source,
    terms: model.terms,
    state: switch (model) {
      rust.ModelItem(installed: true) => const ModelInstalled(),
      rust.ModelItem(downloading: true) => ModelDownloading(
        model.received.toInt(),
      ),
      rust.ModelItem(:final failureCode?) => ModelFailed(failureCode),
      _ => const ModelNotInstalled(),
    },
  );

  Future<T> _reasoned<T>(Future<T> Function() call) async {
    try {
      return await call();
    } on rust.RecordingActionError catch (error) {
      throw ModelsFailure(switch (error) {
        rust.RecordingActionError_Refused(:final reason) => serverReasonOf(
          reason,
        ),
        rust.RecordingActionError_Failed(:final detail) => ServerReason.plain(
          detail,
        ),
      });
    } on Object catch (error) {
      throw ModelsFailure(ServerReason.plain('$error'));
    }
  }
}
