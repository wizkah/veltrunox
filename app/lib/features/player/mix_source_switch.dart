import 'package:material_ui/material_ui.dart';

import 'player_texts.dart';

/// Chooses between the original recording and the stem mix; both choices are
/// visible. Without [onChanged] it takes no input. With [unavailable] set, the
/// mix cannot be chosen and the reason is given.
class MixSourceSwitch extends StatelessWidget {
  const MixSourceSwitch({
    required this.mix,
    this.onChanged,
    this.unavailable,
    this.compact = false,
    super.key,
  });

  /// Whether the stem mix plays.
  final bool mix;
  final ValueChanged<bool>? onChanged;

  /// Narrower: the chosen side shows by its fill alone.
  final bool compact;

  /// Why the mix cannot be chosen, in words.
  final String? unavailable;

  @override
  Widget build(BuildContext context) {
    final change = onChanged;
    final control = SegmentedButton<bool>(
      showSelectedIcon: !compact,
      style: compact
          ? const ButtonStyle(
              padding: WidgetStatePropertyAll(
                EdgeInsets.symmetric(horizontal: 8),
              ),
              visualDensity: VisualDensity.compact,
            )
          : null,
      segments: [
        ButtonSegment(value: false, label: Text(PlayerTexts.sourceOriginal)),
        ButtonSegment(
          value: true,
          label: Text(PlayerTexts.sourceMix),
          // A mix that plays can always be left.
          enabled: unavailable == null || mix,
        ),
      ],
      selected: {mix},
      onSelectionChanged: change == null
          ? null
          : (selected) => change(selected.first),
    );
    final reason = unavailable;
    if (reason == null) return control;
    return Tooltip(message: reason, child: control);
  }
}
