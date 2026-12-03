import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../features/access/access_controller.dart';
import '../features/connection/connection_controller.dart';
import '../features/connection/connection_status.dart';
import '../features/library/library_controller.dart';
import '../features/library/library_selection.dart';
import '../features/mixer/batch_split_choice.dart';
import '../features/mixer/batch_split_panel.dart';
import '../features/mixer/mixer_source.dart';
import '../features/mixer/mixer_texts.dart';
import '../features/mixer/stem_models.dart';
import '../features/models/models_controller.dart';
import '../shared_ui/server_reason.dart';
import '../shared_ui/toast_notice.dart';

/// Whether jobs for several recordings are being queued.
class BatchSplitBusy extends Notifier<bool> {
  @override
  bool build() => false;

  void set(bool busy) => state = busy;
}

final batchSplitBusyProvider = NotifierProvider<BatchSplitBusy, bool>(
  BatchSplitBusy.new,
);

/// The recordings chosen in the library, split with the chosen models.
class BatchSplit extends ConsumerWidget {
  const BatchSplit({required this.recordingIds, super.key});

  /// In list order; at least one.
  final List<int> recordingIds;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // The models the server can split with are the same for every recording.
    final overview = ref.watch(stemsProvider(recordingIds.first)).value;
    final canManage = ref.watch(rightsProvider)?.canManageRecordings ?? false;
    final connected =
        ref.watch(connectionStatusProvider).value == ConnectionStatus.connected;
    final available = overview?.splitModels ?? const <String>{};
    final offered = canManage && (overview?.analysisAvailable ?? false);
    final lacksModel = offered && available.isEmpty;
    final mayManageModels = ref.watch(rightsProvider)?.canManageModels ?? false;
    final downloadable =
        ref.watch(modelsOfferedProvider(lacksModel && mayManageModels)).value ??
        false;
    final regionsOffered = offered && (overview?.findsStructure ?? false);
    final choice = ref.watch(batchSplitChoiceProvider);
    final choosing = ref.read(batchSplitChoiceProvider.notifier);
    return BatchSplitPanel(
      count: recordingIds.length,
      available: available,
      chosen: choice.models,
      offered: offered,
      regionsOffered: regionsOffered,
      regions: choice.regions,
      onToggle: connected ? choosing.toggle : null,
      onToggleRegions: connected ? choosing.toggleRegions : null,
      onSplit: connected && (!lacksModel || regionsOffered)
          ? () => BatchSplitActions(context, ref).split(recordingIds, {
              for (final model in choice.models)
                if (available.contains(model.name)) model,
            }, regions: regionsOffered && choice.regions)
          : null,
      onClear: ref.read(librarySelectionProvider.notifier).clear,
      busy: ref.watch(batchSplitBusyProvider),
      notice: lacksModel
          ? MixerTexts.noSplitModel(downloadable: downloadable)
          : null,
    );
  }
}

/// Queues one split per recording and model, leaves out the models whose
/// stems a recording has already, then, if asked, creating regions where
/// there are or will be stems with drums, bass and vocals, and says what came
/// of it.
class BatchSplitActions {
  const BatchSplitActions(this.context, this.ref);

  final BuildContext context;
  final WidgetRef ref;

  Future<void> split(
    List<int> recordingIds,
    Set<SplitModel> models, {
    bool regions = false,
  }) async {
    final source = ref.read(mixerSourceProvider);
    final busy = ref.read(batchSplitBusyProvider.notifier);
    final container = ProviderScope.containerOf(context, listen: false);
    final messenger = ScaffoldMessenger.of(context);
    final ordered = [
      for (final model in SplitModel.values)
        if (models.contains(model)) model,
    ];
    var queued = 0;
    var skipped = 0;
    var failed = 0;
    var withoutStems = 0;
    ServerReason? reason;
    busy.set(true);
    try {
      for (final id in recordingIds) {
        final Set<String> existing;
        try {
          existing = (await source.stems(id)).sets.toSet();
        } on StemFailure catch (failure) {
          failed += ordered.length + (regions ? 1 : 0);
          reason = failure.reason;
          continue;
        }
        var structured = existing.any(_showsStructure);
        for (final model in ordered) {
          if (existing.contains(model.name)) {
            skipped++;
            continue;
          }
          try {
            await source.split(id, model);
            queued++;
            structured = structured || _showsStructure(model.name);
          } on StemFailure catch (failure) {
            failed++;
            reason = failure.reason;
          }
        }
        if (!regions) continue;
        if (!structured) {
          withoutStems++;
          continue;
        }
        try {
          // Queued behind the splits, it finds the structure in their stems.
          await source.createRegions(id);
          queued++;
        } on StemFailure catch (failure) {
          failed++;
          reason = failure.reason;
        }
      }
    } finally {
      busy.set(false);
      for (final id in recordingIds) {
        container.invalidate(stemsProvider(id));
      }
      await container.read(libraryProvider.notifier).refresh();
    }
    final summary = MixerTexts.batchQueued(
      queued: queued,
      skipped: skipped,
      failed: failed,
      withoutStems: withoutStems,
    );
    final why = reason;
    messenger.showSnackBar(
      SnackBar(
        content: ToastNotice(
          kind: failed > 0 ? ToastKind.warning : ToastKind.success,
          message: why == null ? summary : '$summary: ${serverReasonText(why)}',
        ),
      ),
    );
  }

  /// Every set but that of the vocals alone has drums, bass and vocals.
  static bool _showsStructure(String set) => set != SplitModel.vocals.name;
}
