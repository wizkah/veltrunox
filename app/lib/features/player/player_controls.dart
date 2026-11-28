import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/offline_veil.dart';
import '../../shared_ui/panel_surface.dart';
import 'player_analysis.dart';
import 'player_controller.dart';
import 'player_panels.dart';
import 'player_state.dart';
import 'settings_controls.dart';

/// What a page shows of the loaded recording below the transport bar: [above]
/// and the tempo and pitch panels, or the mix. The shared state is passed in, actions go to
/// the controller. Given a bounded height on a wide screen, it fills it:
/// [above] takes what the panels leave. Otherwise it is as high as its content.
/// Without a connection to the server nothing is processed (D-22).
class PlayerControls extends ConsumerWidget {
  const PlayerControls({
    required this.state,
    required this.analysis,
    this.connected = true,
    this.above,
    this.mix,
    this.mixChanged = false,
    this.mixNote,
    super.key,
  });

  final PlayerState state;
  final PlayerAnalysis? analysis;
  final bool connected;

  /// The waveform, and on a narrow screen the way to the markers.
  final Widget? above;

  /// The stem mix; with it, a switch chooses between the tempo and pitch panels
  /// and the mix.
  final Widget? mix;

  /// Whether the mix differs from the original, for the mark on its side.
  final bool mixChanged;

  /// Said beside the switch while the mix is shown.
  final String? mixNote;

  /// From this width the panels stand beside each other.
  static const _wideMin = 900.0;

  static const _standardTuningHz = 440.0;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final controller = ref.watch(playerControllerProvider);
    Widget settings({required bool sideBySide}) => SettingsControls(
      state: state,
      analysis: analysis,
      sideBySide: sideBySide,
      fill: sideBySide && mix != null,
      onSpeed: controller.setSpeed,
      onTuning: controller.setTuning,
      onKey: controller.setKey,
      onTargetTempo: (bpm) => controller.setTargetTempo(
        targetBpm: bpm,
        recordingBpm: analysis?.tempoBpm ?? bpm,
      ),
    );
    // The standard tuning is where every recording starts, so it is no change,
    // and neither is the recording's own tuning.
    bool playbackChanged() =>
        state.speed != 1 ||
        state.keyShiftSemitones != 0 ||
        (state.tuningHz != _standardTuningHz &&
            state.tuningHz != analysis?.tuningHz);
    Widget panels({required bool wide}) {
      final stems = mix;
      final playback = settings(sideBySide: wide);
      if (stems == null) return playback;
      return PlayerPanels(
        playback: playback,
        mix: stems,
        playbackChanged: playbackChanged(),
        mixChanged: mixChanged,
        note: mixNote,
        fixedHeight: wide,
      );
    }

    return OfflineVeil(
      connected: connected,
      child: LayoutBuilder(
        builder: (context, constraints) {
          final wide = constraints.maxWidth >= _wideMin;
          final bounded = constraints.hasBoundedHeight;
          final stage = above;
          final column = Column(
            mainAxisSize: wide && bounded ? MainAxisSize.max : MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (stage != null) ...[
                if (wide && bounded)
                  Expanded(child: PanelSurface(child: stage))
                else if (wide)
                  PanelSurface(child: stage)
                else
                  stage,
                const SizedBox(height: AppSpace.s3),
              ],
              panels(wide: wide),
            ],
          );
          return !wide && bounded
              ? SingleChildScrollView(child: column)
              : column;
        },
      ),
    );
  }
}
