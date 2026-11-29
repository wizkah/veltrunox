import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/app_icon_button.dart';
import 'player_texts.dart';

/// The volume in the transport bar: a button that opens a narrow panel at the
/// right edge of the screen.
class VolumeButton extends StatelessWidget {
  const VolumeButton({
    required this.percent,
    required this.panel,
    this.enabled = true,
    super.key,
  });

  final int percent;

  /// Built inside the panel; it follows the shared state on its own.
  final WidgetBuilder panel;
  final bool enabled;

  static const _panelWidth = 112.0;
  static const _panelHeight = 360.0;

  @override
  Widget build(BuildContext context) => AppIconButton(
    tooltip: PlayerTexts.volumeOf(percent),
    icon: percent == 0 ? Icons.volume_off : Icons.volume_up,
    onPressed: enabled ? () => _open(context) : null,
  );

  Future<void> _open(BuildContext context) => showGeneralDialog<void>(
    context: context,
    barrierDismissible: true,
    barrierLabel: PlayerTexts.close,
    transitionDuration: AppMotion.normal,
    pageBuilder: (context, _, _) => Align(
      alignment: Alignment.centerRight,
      child: Material(
        color: Theme.of(context).colorScheme.surfaceContainerHigh,
        borderRadius: const BorderRadius.horizontal(
          left: Radius.circular(AppRadius.large),
        ),
        child: SizedBox(
          width: _panelWidth,
          height: _panelHeight,
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: AppSpace.s4),
            child: panel(context),
          ),
        ),
      ),
    ),
    transitionBuilder: (context, animation, _, child) => SlideTransition(
      position: Tween(
        begin: const Offset(1, 0),
        end: Offset.zero,
      ).animate(CurvedAnimation(parent: animation, curve: Curves.easeOut)),
      child: child,
    ),
  );
}
