import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/app_icon_button.dart';
import 'play_mode_toggle.dart';
import 'player_state.dart';
import 'player_texts.dart';

/// Restart, play or pause, and the play mode; [compact] leaves only play.
/// Without a callback a button is disabled.
class TransportControls extends StatelessWidget {
  const TransportControls({
    required this.running,
    required this.playMode,
    required this.onTogglePlay,
    required this.onRestart,
    required this.onPlayMode,
    this.compact = false,
    super.key,
  });

  final bool running;
  final PlayMode playMode;
  final VoidCallback? onTogglePlay;
  final VoidCallback? onRestart;

  /// The play mode toggle was tapped; it switches to the next mode.
  final VoidCallback? onPlayMode;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final play = AppIconButton(
      tooltip: running ? PlayerTexts.pause : PlayerTexts.play,
      onPressed: onTogglePlay,
      icon: running ? Icons.pause : Icons.play_arrow,
      prominent: true,
      extent: compact ? AppSize.touchTarget : AppSize.primaryPlay,
      iconSize: compact ? 32 : 44,
    );
    if (compact) return play;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        RestartButton(onPressed: onRestart),
        const SizedBox(width: AppSpace.s3),
        play,
        const SizedBox(width: AppSpace.s3),
        PlayModeToggle(mode: playMode, onPressed: onPlayMode),
      ],
    );
  }
}

/// Back to the start of the recording.
class RestartButton extends StatelessWidget {
  const RestartButton({required this.onPressed, super.key});

  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) => AppIconButton(
    tooltip: PlayerTexts.restart,
    onPressed: onPressed,
    icon: Icons.skip_previous,
    framed: true,
    extent: AppSize.touchTarget,
    iconSize: 32,
  );
}
