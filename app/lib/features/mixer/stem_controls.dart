import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../shared_ui/throttled_value.dart';
import 'mixer_texts.dart';
import 'stem_toggle.dart';

/// Name, volume, solo and mute of one stem. Without [enabled] they show their
/// values but take no input. A silent stem says why.
class StemControls extends StatefulWidget {
  const StemControls({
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

  /// The name above the row of slider and buttons.
  static const height = 72.0;

  @override
  State<StemControls> createState() => _StemControlsState();
}

class _StemControlsState extends State<StemControls> {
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
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        Text(
          silent
              ? '${widget.name} · '
                    '${widget.muted ? MixerTexts.muted : MixerTexts.notInSolo}'
              : widget.name,
          maxLines: 1,
          overflow: TextOverflow.ellipsis,
          style: Theme.of(context).textTheme.bodyMedium?.copyWith(
            color: silent ? AppColors.textSecondary : AppColors.textPrimary,
          ),
        ),
        Row(
          children: [
            Expanded(
              child: Slider(
                value: _dragged ?? widget.volumePercent.toDouble(),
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
            StemToggle(
              letter: 'S',
              label: MixerTexts.soloOf(widget.name),
              selected: widget.solo,
              color: AppColors.warning,
              onChanged: widget.enabled ? widget.onSolo : null,
            ),
            StemToggle(
              letter: 'M',
              label: MixerTexts.muteOf(widget.name),
              selected: widget.muted,
              color: AppColors.error,
              onChanged: widget.enabled ? widget.onMuted : null,
            ),
          ],
        ),
      ],
    );
  }
}
