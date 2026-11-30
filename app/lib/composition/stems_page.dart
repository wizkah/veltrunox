import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app_shell/shell_destination.dart';
import '../design/tokens/app_colors.dart';
import '../design/tokens/app_geometry.dart';
import '../features/access/access_controller.dart';
import '../features/connection/connection_controller.dart';
import '../features/connection/connection_status.dart';
import '../features/library/library_controller.dart';
import '../features/mixer/mixer_source.dart';
import '../features/mixer/mixer_texts.dart';
import '../features/mixer/stem_actions_bar.dart';
import '../features/mixer/stem_set_picker.dart';
import '../features/models/models_controller.dart';
import '../features/player/player_controller.dart';
import '../features/player/no_recording_notice.dart';
import '../features/player/player_texts.dart';
import '../features/waveform/waveform_view_controller.dart';
import '../shared_ui/app_icon_button.dart';
import '../shared_ui/server_reason.dart';
import '../shared_ui/state_notice.dart';
import 'loaded_recording.dart';
import 'stem_board.dart';
import 'stem_set_actions.dart';

/// Manages and checks the stems of the loaded recording: the actions on its
/// stem sets and a lane per stem. The mix itself is set in the player.
class StemsPage extends ConsumerWidget {
  const StemsPage({super.key});

  /// Below this height the page scrolls as a whole instead of the lanes alone.
  static const _fitHeightMin = 420.0;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(playerStateProvider).value;
    if (state == null) {
      return StateNotice(
        message: PlayerTexts.waiting,
        icon: Icons.hourglass_empty,
      );
    }
    final recordingId = state.recordingId;
    if (recordingId == null) {
      return NoRecordingNotice(
        onChoose: () => ref
            .read(shellDestinationProvider.notifier)
            .select(ShellDestination.library),
      );
    }
    final recording = ref.watch(loadedRecordingProvider);
    // The library is read again when the server reports a change, which may be
    // new stems from another client.
    ref.listen(libraryProvider, (_, _) {
      ref.invalidate(stemsProvider(recordingId));
    });
    final area = _StemsArea(
      recordingId: recordingId,
      title: recording?.title ?? 'recording-$recordingId',
      lengthMs: recording?.lengthMs,
      connected:
          ref.watch(connectionStatusProvider).value ==
          ConnectionStatus.connected,
    );
    return LayoutBuilder(
      builder: (context, bounds) => bounds.maxHeight >= _fitHeightMin
          ? Padding(padding: const EdgeInsets.all(AppSpace.s4), child: area)
          : SingleChildScrollView(
              padding: const EdgeInsets.all(AppSpace.s4),
              child: area,
            ),
    );
  }
}

class _StemsArea extends ConsumerWidget {
  const _StemsArea({
    required this.recordingId,
    required this.title,
    required this.lengthMs,
    required this.connected,
  });

  final int recordingId;
  final String title;
  final int? lengthMs;
  final bool connected;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(playerStateProvider).value;
    final overview = ref.watch(stemsProvider(recordingId)).value;
    final canManage = ref.watch(rightsProvider)?.canManageRecordings ?? false;
    final canControl = ref.watch(rightsProvider)?.canControlPlayback ?? false;
    final busy = ref.watch(stemSetBusyProvider);
    if (state == null || overview == null) {
      return StateNotice(message: MixerTexts.loading, busy: true);
    }
    final actions = StemSetActions(context, ref, recordingId);
    final stems = overview.stems;
    final hasStems = stems.isNotEmpty;
    final percent = overview.analysingPercent;
    final failure = overview.failureCode;
    final view = ref.read(waveformViewProvider(recordingId).notifier);
    final length = lengthMs;
    // What the server still prepares of this recording are its stems.
    final preparation = ref.watch(audioPreparationProvider).value;
    final current = preparation?.recordingId == recordingId
        ? preparation
        : null;
    final preparing = hasStems ? current?.percent : null;
    Future<void> zoom(double factor) async {
      final position = await ref.read(playerSourceProvider).position();
      view.zoomByButton(factor, playheadMs: position ?? 0);
    }

    final idle = canManage && connected && percent == null;
    final canSplit = idle && overview.analysisAvailable;
    final lacksModel = canSplit && overview.splitModels.isEmpty;
    final mayManageModels = ref.watch(rightsProvider)?.canManageModels ?? false;
    final downloadable =
        ref.watch(modelsOfferedProvider(lacksModel && mayManageModels)).value ??
        false;
    final bar = StemActionsBar(
      onSplit: canSplit ? actions.split : null,
      splitModels: overview.splitModels,
      existingSets: overview.sets.toSet(),
      setPicker: switch (overview.selectedSet) {
        final selected? => StemSetPicker(
          sets: overview.sets,
          selected: selected,
          onSelect: canControl && connected && !busy ? actions.select : null,
          onDelete: canManage && connected && !busy && percent == null
              ? () => actions.delete(selected)
              : null,
        ),
        null => null,
      },
      onCreateRegions: idle && hasStems && overview.regionsAvailable
          ? actions.createRegions
          : null,
      onImport: canManage && connected
          ? () => actions.import(replacing: hasStems)
          : null,
      onExport: hasStems && connected ? () => actions.export(title) : null,
      busy: busy,
      zoom: hasStems
          ? [
              AppIconButton(
                icon: Icons.zoom_in,
                tooltip: MixerTexts.zoomIn,
                onPressed: () => zoom(2),
              ),
              AppIconButton(
                icon: Icons.zoom_out,
                tooltip: MixerTexts.zoomOut,
                onPressed: () => zoom(0.5),
              ),
              AppIconButton(
                icon: Icons.fit_screen,
                tooltip: MixerTexts.fit,
                onPressed: view.fit,
              ),
            ]
          : const [],
    );
    return LayoutBuilder(
      builder: (context, bounds) {
        final board = !hasStems || length == null
            ? StateNotice(message: MixerTexts.none, icon: Icons.graphic_eq)
            : StemBoard(
                recordingId: recordingId,
                durationMs: length,
                stems: stems,
                state: state,
                connected: connected,
              );
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          mainAxisSize: MainAxisSize.min,
          children: [
            bar,
            if (lacksModel)
              Text(MixerTexts.noSplitModel(downloadable: downloadable)),
            if (preparing != null)
              Semantics(
                liveRegion: true,
                child: Text(MixerTexts.preparingStems(preparing)),
              ),
            if (percent != null)
              Semantics(
                liveRegion: true,
                child: Text(
                  overview.creatingRegions
                      ? MixerTexts.creatingRegions(percent)
                      : MixerTexts.splitting(percent),
                ),
              ),
            if (failure != null)
              Text(
                serverReasonText(ServerReason(failure)),
                style: const TextStyle(color: AppColors.error),
              ),
            const SizedBox(height: AppSpace.s2),
            if (bounds.hasBoundedHeight) Flexible(child: board) else board,
          ],
        );
      },
    );
  }
}
