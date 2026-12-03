import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'stem_models.dart';

/// What to do with several recordings: split them with [models] and, with
/// [regions], create regions from their stems afterwards.
class BatchChoice {
  const BatchChoice({this.models = const {}, this.regions = false});

  final Set<SplitModel> models;
  final bool regions;
}

/// The choice for several recordings; kept while the application runs, so
/// the next selection starts with the same choice.
class BatchSplitChoice extends Notifier<BatchChoice> {
  @override
  BatchChoice build() => const BatchChoice();

  void toggle(SplitModel model) => state = BatchChoice(
    models: state.models.contains(model)
        ? ({...state.models}..remove(model))
        : {...state.models, model},
    regions: state.regions,
  );

  void toggleRegions() =>
      state = BatchChoice(models: state.models, regions: !state.regions);
}

final batchSplitChoiceProvider =
    NotifierProvider<BatchSplitChoice, BatchChoice>(BatchSplitChoice.new);
