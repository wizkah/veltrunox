import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app_shell/shell_destination.dart';
import '../design/tokens/app_geometry.dart';
import '../features/access/access_controller.dart';
import '../features/connection/connection_controller.dart';
import '../features/connection/connection_status.dart';
import '../features/library/library_controller.dart';
import '../features/mixer/mix_strip.dart';
import '../features/mixer/mix_strip_row.dart';
import '../features/mixer/mixer_source.dart';
import '../features/mixer/mixer_texts.dart';
import '../features/mixer/stem_models.dart';
import '../features/player/player_controller.dart';
import '../features/player/player_panels.dart';
import '../features/player/player_state.dart';
import '../shared_ui/panel_surface.dart';
import '../shared_ui/state_notice.dart';
import 'loaded_recording.dart';

/// The stems of the loaded recording; `null` while it has none or they are not
/// read yet. Only a recording with stems is asked for them.
final loadedStemsProvider = Provider<StemOverview?>((ref) {
  final recording = ref.watch(loadedRecordingProvider);
  if (recording == null || !recording.hasStems) return null;
  return ref.watch(stemsProvider(recording.id)).value;
});

/// Whether a stem of the loaded recording is turned down, muted or soloed.
final mixChangedProvider = Provider<bool>((ref) {
  final stems = ref.watch(loadedStemsProvider)?.stems.length ?? 0;
  final channels = ref.watch(playerStateProvider).value?.stemChannels;
  return (channels ?? const <StemChannel>[])
      .take(stems)
      .any((c) => c.volumePercent != 100 || c.muted || c.solo);
});

/// What the player says beside the switch: that the original plays while the
/// mix is shown.
final mixNoteProvider = Provider<String?>((ref) {
  final enabled = ref.watch(playerStateProvider).value?.stemsEnabled ?? false;
  final shown = ref.watch(playerPanelProvider) == PlayerPanel.mix;
  return shown && !enabled && ref.watch(loadedStemsProvider) != null
      ? MixerTexts.originalPlays
      : null;
});

/// The player's mix: one strip per stem of the selected set, wired to the
/// shared player. While the original plays the strips are inactive.
class PlayerMix extends ConsumerWidget {
  const PlayerMix({required this.recordingId, super.key});

  final int recordingId;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // The library is read again when the server reports a change, which may be
    // another set of stems chosen by another client.
    ref.listen(libraryProvider, (_, _) {
      ref.invalidate(stemsProvider(recordingId));
    });
    final recording = ref.watch(loadedRecordingProvider);
    if (!(recording?.hasStems ?? false)) {
      return _NoStems(
        onOpenStems: () => ref
            .read(shellDestinationProvider.notifier)
            .select(ShellDestination.mixer),
      );
    }
    final overview = ref.watch(loadedStemsProvider);
    final state = ref.watch(playerStateProvider).value;
    if (overview == null || state == null) {
      return StateNotice(message: MixerTexts.loading, busy: true);
    }
    final connected =
        ref.watch(connectionStatusProvider).value == ConnectionStatus.connected;
    final enabled =
        connected &&
        state.stemsEnabled &&
        (ref.watch(rightsProvider)?.canControlPlayback ?? false);
    final player = ref.read(playerControllerProvider);
    return PanelSurface(
      child: MixStripRow(
        strips: [
          for (final (index, stem) in overview.stems.indexed)
            _strip(
              index,
              stem,
              index < state.stemChannels.length
                  ? state.stemChannels[index]
                  : const StemChannel(),
              enabled,
              player,
            ),
        ],
      ),
    );
  }

  Widget _strip(
    int index,
    Stem stem,
    StemChannel channel,
    bool enabled,
    PlayerController player,
  ) => MixStrip(
    key: ValueKey(stem.key),
    name: stem.name,
    volumePercent: channel.volumePercent,
    muted: channel.muted,
    solo: channel.solo,
    audible: channel.audible,
    enabled: enabled,
    onVolume: (percent) => player.setStemVolume(index, percent),
    onMuted: (muted) => player.setStemMuted(index, muted),
    onSolo: (solo) => player.setStemSolo(index, solo),
  );
}

class _NoStems extends StatelessWidget {
  const _NoStems({required this.onOpenStems});

  final VoidCallback onOpenStems;

  @override
  Widget build(BuildContext context) => PanelSurface(
    child: Column(
      mainAxisAlignment: MainAxisAlignment.center,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(MixerTexts.none, textAlign: TextAlign.center),
        const SizedBox(height: AppSpace.s2),
        TextButton(onPressed: onOpenStems, child: Text(MixerTexts.toStemsPage)),
      ],
    ),
  );
}
