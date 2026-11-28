import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import 'mixer_texts.dart';
import 'stem_toggle.dart';

/// Name, solo and mute of one stem, for listening in. Without [enabled] they
/// show their values but take no input. A silent stem says why.
class StemControls extends StatelessWidget {
  const StemControls({
    required this.name,
    required this.muted,
    required this.solo,
    required this.audible,
    required this.enabled,
    required this.onMuted,
    required this.onSolo,
    super.key,
  });

  final String name;
  final bool muted;
  final bool solo;
  final bool audible;
  final bool enabled;
  final ValueChanged<bool> onMuted;
  final ValueChanged<bool> onSolo;

  @override
  Widget build(BuildContext context) {
    final silent = enabled && !audible;
    return Row(
      children: [
        Expanded(
          child: Text(
            silent
                ? '$name · ${muted ? MixerTexts.muted : MixerTexts.notInSolo}'
                : name,
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            style: Theme.of(context).textTheme.bodyMedium?.copyWith(
              color: silent ? AppColors.textSecondary : AppColors.textPrimary,
            ),
          ),
        ),
        StemToggle(
          letter: 'S',
          label: MixerTexts.soloOf(name),
          selected: solo,
          color: AppColors.warning,
          onChanged: enabled ? onSolo : null,
        ),
        StemToggle(
          letter: 'M',
          label: MixerTexts.muteOf(name),
          selected: muted,
          color: AppColors.error,
          onChanged: enabled ? onMuted : null,
        ),
      ],
    );
  }
}
