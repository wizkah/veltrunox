import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app_shell/shell_destination.dart';
import '../design/tokens/app_geometry.dart';
import '../features/access/access_controller.dart';
import '../features/connection/connection_controller.dart';
import '../features/connection/connection_status.dart';
import '../features/player/mix_source_switch.dart';
import '../features/player/now_playing_label.dart';
import '../features/player/play_mode_toggle.dart';
import '../features/player/player_controller.dart';
import '../features/player/player_state.dart';
import '../features/player/player_texts.dart';
import '../features/player/scrub_preview.dart';
import '../features/player/space_toggles_playback.dart';
import '../features/player/transport_bar.dart';
import '../features/player/transport_clock.dart';
import '../features/player/transport_controls.dart';
import '../features/player/transport_more_button.dart';
import '../features/player/volume_button.dart';
import '../features/player/volume_control.dart';
import '../shared_ui/offline_veil.dart';
import 'loaded_recording.dart';
import 'transport_overview.dart';

/// The transport bar wired to the shared player, the library and the
/// navigation. It is the same on every main page. Without a loaded recording
/// or a connection nothing in it can be used.
class TransportDock extends ConsumerWidget {
  const TransportDock({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(playerStateProvider).value;
    final connected =
        ref.watch(connectionStatusProvider).value == ConnectionStatus.connected;
    final canControl = ref.watch(rightsProvider)?.canControlPlayback ?? false;
    final recordingId = state?.recordingId;
    final usable = recordingId != null && connected && canControl;
    final running = ref.watch(shownRunningProvider);
    final player = ref.read(playerControllerProvider);
    final form = TransportBarForm.forWidth(MediaQuery.sizeOf(context).width);
    final compact = form == TransportBarForm.compact;
    final recording = ref.watch(loadedRecordingProvider);
    final lengthMs = recording?.lengthMs;

    return SpaceTogglesPlayback(
      onToggle: usable ? () => player.togglePlay(running: running) : null,
      child: OfflineVeil(
        connected: connected,
        child: TransportBar(
          form: form,
          recording: _recording(ref, state),
          controls: TransportControls(
            running: running,
            playMode: state?.playMode ?? PlayMode.toEnd,
            compact: compact,
            onTogglePlay: usable
                ? () => player.togglePlay(running: running)
                : null,
            onRestart: usable ? player.restart : null,
            onPlayMode: usable
                ? () => player.setPlayMode(state!.playMode.next)
                : null,
          ),
          overview: TransportOverview(
            recordingId: recordingId,
            lengthMs: lengthMs,
            enabled: usable,
          ),
          clock: _Clock(recordingId: recordingId, lengthMs: lengthMs),
          source: _source(
            ref,
            state,
            usable: usable,
            // In one row the overview needs the room.
            compact: form != TransportBarForm.twoRows,
          ),
          extra: compact
              ? TransportMoreButton(
                  enabled: usable,
                  sheet: (_) => const _MoreControls(),
                )
              : VolumeButton(
                  percent: state?.volumePercent ?? 0,
                  enabled: usable,
                  panel: (_) => const _VolumePanel(),
                ),
        ),
      ),
    );
  }

  Widget _recording(WidgetRef ref, PlayerState? state) {
    if (state == null || state.recordingId == null) return const _NoRecording();
    final recording = ref.watch(loadedRecordingProvider);
    return NowPlayingLabel(
      title: recording?.title ?? '',
      analysis: ref.watch(loadedAnalysisProvider),
      lengthMs: recording?.lengthMs,
      speed: state.speed,
      keyShiftSemitones: state.keyShiftSemitones,
      onOpen: () => ref
          .read(shellDestinationProvider.notifier)
          .select(ShellDestination.player),
    );
  }

  /// The mix needs stems, and the server must have them ready to be heard.
  Widget _source(
    WidgetRef ref,
    PlayerState? state, {
    required bool usable,
    required bool compact,
  }) {
    final hasStems = ref.watch(loadedRecordingProvider)?.hasStems ?? false;
    final preparation = ref.watch(audioPreparationProvider).value;
    final preparing =
        preparation != null &&
        preparation.recordingId == state?.recordingId &&
        (preparation.percent != null || preparation.failure != null);
    return MixSourceSwitch(
      mix: state?.stemsEnabled ?? false,
      compact: compact,
      onChanged: usable
          ? ref.read(playerControllerProvider).setStemsEnabled
          : null,
      unavailable: !hasStems
          ? PlayerTexts.noStems
          : preparing
          ? PlayerTexts.stemsNotReady
          : null,
    );
  }
}

class _NoRecording extends StatelessWidget {
  const _NoRecording();

  @override
  Widget build(BuildContext context) => Text(
    PlayerTexts.nothingSelected,
    maxLines: 2,
    overflow: TextOverflow.ellipsis,
    style: Theme.of(context).textTheme.bodySmall,
  );
}

/// Reads the position itself, so the bar is not rebuilt ten times a second.
class _Clock extends ConsumerWidget {
  const _Clock({required this.recordingId, required this.lengthMs});

  final int? recordingId;
  final int? lengthMs;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final position = ref.watch(playerPositionProvider).value ?? 0;
    final length = recordingId == null ? null : lengthMs;
    return TransportClock(
      positionMs: length == null ? position : position.clamp(0, length),
      lengthMs: length,
    );
  }
}

/// What the compact bar shows in its sheet: restart, play mode and volume.
class _MoreControls extends ConsumerWidget {
  const _MoreControls();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(playerStateProvider).value;
    final player = ref.read(playerControllerProvider);
    if (state == null) return const SizedBox.shrink();
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceEvenly,
          children: [
            RestartButton(onPressed: player.restart),
            PlayModeToggle(
              mode: state.playMode,
              onPressed: () => player.setPlayMode(state.playMode.next),
            ),
          ],
        ),
        const SizedBox(height: AppSpace.s3),
        VolumeControl(
          percent: state.volumePercent,
          onChanged: player.setVolume,
        ),
      ],
    );
  }
}

/// The upright volume in its panel; unusable once the connection is lost.
class _VolumePanel extends ConsumerWidget {
  const _VolumePanel();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(playerStateProvider).value;
    final connected =
        ref.watch(connectionStatusProvider).value == ConnectionStatus.connected;
    return VolumeControl(
      percent: state?.volumePercent ?? 0,
      vertical: true,
      onChanged: connected
          ? ref.read(playerControllerProvider).setVolume
          : null,
    );
  }
}
