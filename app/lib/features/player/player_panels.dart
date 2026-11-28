import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import 'player_texts.dart';

/// What the panel below the waveform shows.
enum PlayerPanel { playback, mix }

/// The chosen panel of this client; it is not shared.
class PlayerPanelChoice extends Notifier<PlayerPanel> {
  @override
  PlayerPanel build() => PlayerPanel.playback;

  void select(PlayerPanel panel) => state = panel;
}

final playerPanelProvider = NotifierProvider<PlayerPanelChoice, PlayerPanel>(
  PlayerPanelChoice.new,
);

/// A two-way switch and the chosen panel. Both panels are as high as the higher
/// one, so switching moves nothing above. A side whose content differs from the
/// original carries a mark.
class PlayerPanels extends ConsumerWidget {
  const PlayerPanels({
    required this.playback,
    required this.mix,
    this.playbackChanged = false,
    this.mixChanged = false,
    this.note,
    this.fixedHeight = false,
    super.key,
  });

  final Widget playback;
  final Widget mix;
  final bool playbackChanged;
  final bool mixChanged;

  /// A word beside the switch, for example that the original plays.
  final String? note;

  /// Both panels get one height to fill (panels side by side); without it each
  /// is as high as its content and the space is that of the higher one.
  final bool fixedHeight;

  /// The height of a filled panel: its controls, and its texts at their scale.
  static const _controlsHeight = 190.0;
  static const _textHeight = 62.0;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final chosen = ref.watch(playerPanelProvider);
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            // Shrinks where a narrow screen has no room for it.
            Flexible(
              child: FittedBox(
                fit: BoxFit.scaleDown,
                child: SegmentedButton<PlayerPanel>(
                  showSelectedIcon: false,
                  segments: [
                    _segment(
                      PlayerPanel.playback,
                      PlayerTexts.panelPlayback,
                      playbackChanged,
                    ),
                    _segment(PlayerPanel.mix, PlayerTexts.panelMix, mixChanged),
                  ],
                  selected: {chosen},
                  onSelectionChanged: (selected) => ref
                      .read(playerPanelProvider.notifier)
                      .select(selected.first),
                ),
              ),
            ),
            const SizedBox(width: AppSpace.s3),
            if (note != null)
              Expanded(
                child: Text(
                  note!,
                  style: Theme.of(context).textTheme.bodySmall,
                ),
              ),
          ],
        ),
        const SizedBox(height: AppSpace.s2),
        _sized(
          context,
          IndexedStack(
            index: chosen.index,
            sizing: StackFit.passthrough,
            children: [playback, mix],
          ),
        ),
      ],
    );
  }

  Widget _sized(BuildContext context, Widget panels) => fixedHeight
      ? SizedBox(
          height:
              _controlsHeight +
              MediaQuery.textScalerOf(context).scale(_textHeight),
          child: panels,
        )
      : panels;

  ButtonSegment<PlayerPanel> _segment(
    PlayerPanel panel,
    String name,
    bool changed,
  ) => ButtonSegment(
    value: panel,
    label: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(name),
        if (changed) ...[
          const SizedBox(width: AppSpace.s2),
          Icon(
            Icons.circle,
            size: AppSpace.s2,
            color: AppColors.warning,
            semanticLabel: PlayerTexts.panelChanged(name),
          ),
        ],
      ],
    ),
  );
}
