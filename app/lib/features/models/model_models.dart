/// Where a model of the analysis stands on the server.
sealed class ModelState {
  const ModelState();
}

class ModelNotInstalled extends ModelState {
  const ModelNotInstalled();
}

class ModelDownloading extends ModelState {
  const ModelDownloading(this.received);

  /// Bytes that have arrived.
  final int received;
}

class ModelInstalled extends ModelState {
  const ModelInstalled();
}

/// The last download failed.
class ModelFailed extends ModelState {
  const ModelFailed(this.code);

  /// The code of the server's reason.
  final String code;
}

/// One model the server can download.
class AnalysisModel {
  const AnalysisModel({
    required this.id,
    required this.bytes,
    required this.source,
    required this.terms,
    required this.state,
  });

  /// The name of the model on the server.
  final String id;

  /// The size of the download.
  final int bytes;

  /// Where it is downloaded from.
  final String source;

  /// The code of the terms its source states.
  final String terms;
  final ModelState state;
}

class ModelList {
  const ModelList({required this.available, this.models = const []});

  /// Whether the server can download models at all.
  final bool available;
  final List<AnalysisModel> models;
}
