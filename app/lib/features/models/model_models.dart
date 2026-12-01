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

/// The switch of the graphics card on the server's machine.
class GraphicsCard {
  const GraphicsCard({required this.enabled, required this.ready});

  /// Whether it is used where it can be.
  final bool enabled;

  /// Whether what it needs is there.
  final bool ready;
}

/// The name the server gives the libraries of the graphics card among its
/// downloads.
const graphicsCardLibraries = 'cuda';

class ModelList {
  const ModelList({
    required this.available,
    this.models = const [],
    this.graphicsCard,
  });

  /// Whether the server can download models at all.
  final bool available;
  final List<AnalysisModel> models;

  /// Absent where the server's machine has no card it could use.
  final GraphicsCard? graphicsCard;
}
