import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/app_icon_button.dart';
import 'player_texts.dart';

/// On a phone: opens a sheet with the transport controls that do not fit into
/// the bar.
class TransportMoreButton extends StatelessWidget {
  const TransportMoreButton({
    required this.sheet,
    this.enabled = true,
    super.key,
  });

  /// Built inside the sheet; it follows the shared state on its own.
  final WidgetBuilder sheet;
  final bool enabled;

  @override
  Widget build(BuildContext context) => AppIconButton(
    tooltip: PlayerTexts.moreControls,
    icon: Icons.more_vert,
    onPressed: enabled
        ? () => showModalBottomSheet<void>(
            context: context,
            builder: (context) => SafeArea(
              child: Padding(
                padding: const EdgeInsets.all(AppSpace.s4),
                child: sheet(context),
              ),
            ),
          )
        : null,
  );
}
