import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/panel_surface.dart';
import '../../shared_ui/state_notice.dart';
import 'no_recording_notice.dart';
import 'player_analysis.dart';
import 'player_controller.dart';
import 'player_controls.dart';
import 'player_texts.dart';
import 'player_state.dart';

/// The player page: the loaded recording with its controls and its markers.
/// What the markers look like is passed in, so the player knows no marker
/// feature: [markers] stands beside the controls on a wide screen, [markerOpener]
/// replaces it on a narrow one.
class PlayerScreen extends ConsumerWidget {
  const PlayerScreen({
    required this.onChooseRecording,
    this.analysis,
    this.connected = true,
    this.markers,
    this.markerOpener,
    this.waveform,
    this.mix,
    this.mixChanged = false,
    this.mixNote,
    super.key,
  });

  /// Leads to the place where a recording is chosen (the library).
  final VoidCallback onChooseRecording;

  final PlayerAnalysis? analysis;

  /// Whether the server is connected; without it the controls are disabled.
  final bool connected;
  final Widget? markers;
  final Widget? markerOpener;

  /// Shown above the settings.
  final Widget? waveform;

  /// The stem mix, passed in so the player knows no mixer.
  final Widget? mix;
  final bool mixChanged;
  final String? mixNote;

  /// From this width the markers stand beside the controls.
  static const _markersBesideMin = AppBreakpoint.desktopMin;
  static const _markerColumnWidth = 380.0;

  /// From this height (and when the markers stand beside) the page fits the
  /// screen: the markers list and the regions scroll on their own. Below it
  /// even the smallest waveform and one region lane do not fit, and the whole
  /// page scrolls.
  static const _fitHeightMin = 680.0;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(playerStateProvider);
    final loaded = state.value;
    if (loaded == null) {
      // A still icon rather than a spinner: the shared state usually arrives
      // at once, and a spinner would flicker.
      return StateNotice(
        message: PlayerTexts.waiting,
        icon: Icons.hourglass_empty,
      );
    }
    if (loaded.recordingId == null) {
      return NoRecordingNotice(onChoose: onChooseRecording);
    }
    return _page(loaded);
  }

  Widget _page(PlayerState loaded) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final beside = constraints.maxWidth >= _markersBesideMin;
        final controls = PlayerControls(
          state: loaded,
          analysis: analysis,
          connected: connected,
          above: _stage(showMarkerOpener: !beside),
          mix: mix,
          mixChanged: mixChanged,
          mixNote: mixNote,
        );
        final fits =
            beside &&
            constraints.hasBoundedHeight &&
            constraints.maxHeight >= _fitHeightMin;
        final main = controls;
        if (!beside) {
          return SingleChildScrollView(
            padding: const EdgeInsets.all(AppSpace.s4),
            child: main,
          );
        }
        final row = Row(
          crossAxisAlignment: fits
              ? CrossAxisAlignment.stretch
              : CrossAxisAlignment.start,
          children: [
            if (markers != null) ...[
              SizedBox(
                width: _markerColumnWidth,
                child: PanelSurface(child: markers!),
              ),
              const SizedBox(width: AppSpace.s6),
            ],
            Expanded(child: main),
          ],
        );
        return fits
            ? Padding(padding: const EdgeInsets.all(AppSpace.s4), child: row)
            : SingleChildScrollView(
                padding: const EdgeInsets.all(AppSpace.s4),
                child: row,
              );
      },
    );
  }

  /// What stands above the settings: on a narrow screen the way to the
  /// markers, then the waveform.
  Widget? _stage({required bool showMarkerOpener}) {
    final opener = showMarkerOpener ? markerOpener : null;
    if (opener == null) return waveform;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Align(alignment: Alignment.centerLeft, child: opener),
        if (waveform != null) const SizedBox(height: AppSpace.s3),
        ?waveform,
      ],
    );
  }
}
