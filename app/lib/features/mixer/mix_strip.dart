import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/throttled_value.dart';
import 'mixer_texts.dart';
import 'stem_toggle.dart';

/// One channel of the mix: name, upright volume, solo and mute. Without
/// [enabled] it shows its values but takes no input. A silent stem is dimmed
/// and says why.
class MixStrip extends StatefulWidget {
  const MixStrip({
    required this.name,
    required this.volumePercent,
    required this.muted,
    required this.solo,
    required this.audible,
    required this.enabled,
    required this.onVolume,
    required this.onMuted,
    required this.onSolo,
    super.key,
  });

  final String name;
  final int volumePercent;
  final bool muted;
  final bool solo;
  final bool audible;
  final bool enabled;
  final ValueChanged<int> onVolume;
  final ValueChanged<bool> onMuted;
  final ValueChanged<bool> onSolo;

  /// The least width a strip needs.
  static const minWidth = 76.0;
  static const _faderLength = 120.0;

  /// Narrower than a touch target, so four strips fit side by side on a phone.
  static const _toggleWidth = 36.0;

  @override
  State<MixStrip> createState() => _MixStripState();
}

class _MixStripState extends State<MixStrip> {
  late final ThrottledValue<int> _live = ThrottledValue(
    (percent) => widget.onVolume(percent),
  );

  /// The value under the finger; `null` shows the shared one.
  double? _dragged;

  @override
  void dispose() {
    _live.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final silent = widget.enabled && !widget.audible;
    final style = Theme.of(context).textTheme.bodyMedium;
    final shown = _dragged ?? widget.volumePercent.toDouble();
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(
          widget.name,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: style?.copyWith(
            color: silent ? AppColors.textSecondary : AppColors.textPrimary,
          ),
        ),
        Text(
          silent
              ? (widget.muted ? MixerTexts.muted : MixerTexts.notInSolo)
              : '${shown.round()} %',
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: Theme.of(context).textTheme.bodySmall,
        ),
        SizedBox(
          height: MixStrip._faderLength,
          child: RotatedBox(
            quarterTurns: 3,
            child: Slider(
              // Only the thumb's room at the ends, so the fader has its way.
              padding: const EdgeInsets.symmetric(horizontal: AppSpace.s2),
              value: shown.clamp(0, 100),
              max: 100,
              semanticFormatterCallback: (value) =>
                  '${MixerTexts.volumeOf(widget.name)} ${value.round()} %',
              onChanged: widget.enabled
                  ? (value) {
                      setState(() => _dragged = value);
                      _live.add(value.round());
                    }
                  : null,
              onChangeEnd: (value) {
                setState(() => _dragged = null);
                _live.cancel();
                widget.onVolume(value.round());
              },
            ),
          ),
        ),
        Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            StemToggle(
              letter: 'S',
              label: MixerTexts.soloOf(widget.name),
              selected: widget.solo,
              color: AppColors.warning,
              onChanged: widget.enabled ? widget.onSolo : null,
              width: MixStrip._toggleWidth,
            ),
            StemToggle(
              letter: 'M',
              label: MixerTexts.muteOf(widget.name),
              selected: widget.muted,
              color: AppColors.error,
              onChanged: widget.enabled ? widget.onMuted : null,
              width: MixStrip._toggleWidth,
            ),
          ],
        ),
      ],
    );
  }
}
