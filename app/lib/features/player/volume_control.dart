import 'package:material_ui/material_ui.dart';

import 'player_texts.dart';
import '../../shared_ui/throttled_value.dart';

/// Identifies the volume slider.
const volumeSliderKey = ValueKey('volume-slider');

/// The output volume of the server in one row or, with [vertical], standing
/// with the maximum at the top. Everyone sees the change at once, so the slider
/// reports while it is dragged, not only when it is let go. Without [onChanged]
/// it takes no input.
class VolumeControl extends StatefulWidget {
  const VolumeControl({
    required this.percent,
    required this.onChanged,
    this.vertical = false,
    super.key,
  });

  final int percent;
  final ValueChanged<int>? onChanged;
  final bool vertical;

  @override
  State<VolumeControl> createState() => _VolumeControlState();
}

class _VolumeControlState extends State<VolumeControl> {
  static const _valueWidth = 56.0;

  late final ThrottledValue<int> _live = ThrottledValue(
    (percent) => widget.onChanged?.call(percent),
  );

  /// The volume under the handle while it is dragged.
  double? _dragged;

  @override
  void dispose() {
    _live.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final shown = _dragged ?? widget.percent.toDouble();
    final change = widget.onChanged;
    final icon = Tooltip(
      message: PlayerTexts.volume,
      child: Icon(
        shown == 0 ? Icons.volume_off : Icons.volume_up,
        color: Theme.of(context).colorScheme.tertiary,
        semanticLabel: PlayerTexts.volume,
      ),
    );
    final slider = KeyedSubtree(
      key: volumeSliderKey,
      child: Slider(
        value: shown.clamp(0, 100),
        max: 100,
        semanticFormatterCallback: (value) =>
            '${PlayerTexts.volume} ${PlayerTexts.volumeValue(value)}',
        onChanged: change == null
            ? null
            : (value) {
                setState(() => _dragged = value);
                _live.add(value.round());
              },
        onChangeEnd: (value) {
          setState(() => _dragged = null);
          _live.cancel();
          change?.call(value.round());
        },
      ),
    );
    final value = SizedBox(
      width: _valueWidth,
      child: Text(
        PlayerTexts.volumeValue(shown),
        maxLines: 1,
        softWrap: false,
        textAlign: widget.vertical ? TextAlign.center : null,
      ),
    );
    if (widget.vertical) {
      return Column(
        children: [
          icon,
          Expanded(child: RotatedBox(quarterTurns: 3, child: slider)),
          value,
        ],
      );
    }
    return Row(
      children: [
        icon,
        Expanded(child: slider),
        value,
      ],
    );
  }
}
