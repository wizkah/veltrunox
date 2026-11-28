import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import 'mixer_texts.dart';
import 'split_menu_button.dart';
import 'stem_models.dart';

/// The switch between stems and original, and what can be done with the stem
/// set. An action without a callback is not shown (missing right or no stems);
/// the switch needs stems.
class StemActionsBar extends StatelessWidget {
  const StemActionsBar({
    required this.stemsEnabled,
    this.onEnabled,
    this.stemsReady = true,
    this.onSplit,
    this.existingSets = const {},
    this.setPicker,
    this.onCreateRegions,
    this.onImport,
    this.onExport,
    this.busy = false,
    this.zoom = const [],
    super.key,
  });

  final bool stemsEnabled;
  final ValueChanged<bool>? onEnabled;

  /// Until the stems can be heard they cannot be switched on, only off.
  final bool stemsReady;

  /// Told which model to split with.
  final ValueChanged<SplitModel>? onSplit;

  /// Models the recording has stems of.
  final Set<String> existingSets;

  /// Which set of stems is shown, if there is one.
  final Widget? setPicker;
  final VoidCallback? onCreateRegions;
  final VoidCallback? onImport;
  final VoidCallback? onExport;

  /// A package is on its way; the actions wait.
  final bool busy;

  /// View buttons at the end of the bar.
  final List<Widget> zoom;

  @override
  Widget build(BuildContext context) => Wrap(
    spacing: AppSpace.s2,
    runSpacing: AppSpace.s2,
    crossAxisAlignment: WrapCrossAlignment.center,
    children: [
      if (onEnabled != null)
        MergeSemantics(
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Switch(
                value: stemsEnabled,
                onChanged: stemsReady || stemsEnabled ? onEnabled : null,
              ),
              const SizedBox(width: AppSpace.s2),
              Text(MixerTexts.stems),
            ],
          ),
        ),
      if (setPicker != null)
        SizedBox(width: AppSpace.s2 * 47, child: setPicker),
      if (onSplit != null)
        SplitMenuButton(onSplit: busy ? null : onSplit, existing: existingSets),
      if (onCreateRegions != null)
        ActionButton(
          label: MixerTexts.createRegions,
          icon: Icons.auto_awesome,
          kind: ActionKind.secondary,
          onPressed: busy ? null : onCreateRegions,
        ),
      if (onImport != null)
        ActionButton(
          label: MixerTexts.import,
          icon: Icons.upload_file,
          kind: ActionKind.secondary,
          loading: busy,
          onPressed: onImport,
        ),
      if (onExport != null)
        ActionButton(
          label: MixerTexts.export,
          icon: Icons.download,
          kind: ActionKind.secondary,
          onPressed: busy ? null : onExport,
        ),
      ...zoom,
    ],
  );
}
