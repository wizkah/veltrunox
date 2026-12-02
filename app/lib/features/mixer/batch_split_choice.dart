import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'stem_models.dart';

/// The models chosen to split several recordings with; kept while the
/// application runs, so the next selection starts with the same choice.
class BatchSplitChoice extends Notifier<Set<SplitModel>> {
  @override
  Set<SplitModel> build() => const {};

  void toggle(SplitModel model) => state = state.contains(model)
      ? ({...state}..remove(model))
      : {...state, model};
}

final batchSplitChoiceProvider =
    NotifierProvider<BatchSplitChoice, Set<SplitModel>>(BatchSplitChoice.new);
