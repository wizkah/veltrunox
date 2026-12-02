import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/app_icon_button.dart';
import 'mixer_texts.dart';
import 'model_choice_menu.dart';
import 'stem_models.dart';

/// Several chosen recordings: how many, the models to split them with and
/// "Split". Unless splitting is [offered] (no right, no analysis program) only
/// the count and the way out of the selection show.
class BatchSplitPanel extends StatelessWidget {
  const BatchSplitPanel({
    required this.count,
    required this.offered,
    required this.available,
    required this.chosen,
    required this.onToggle,
    required this.onSplit,
    required this.onClear,
    this.busy = false,
    this.notice,
    super.key,
  });

  /// How many recordings are chosen.
  final int count;
  final bool offered;

  /// The names of the models that can be split with now.
  final Set<String> available;
  final Set<SplitModel> chosen;
  final ValueChanged<SplitModel>? onToggle;

  /// Without it "Split" is disabled.
  final VoidCallback? onSplit;
  final VoidCallback onClear;

  /// The jobs are being queued.
  final bool busy;

  /// Why splitting is not possible, in words.
  final String? notice;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context).textTheme;
    final ticked = chosen.where((model) => available.contains(model.name));
    return SingleChildScrollView(
      padding: const EdgeInsets.all(AppSpace.s4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              const Icon(Icons.checklist, color: AppColors.accentSoft),
              const SizedBox(width: AppSpace.s2),
              Expanded(
                child: Text(
                  MixerTexts.recordingsChosen(count),
                  style: theme.titleMedium,
                ),
              ),
              AppIconButton(
                icon: Icons.close,
                tooltip: MixerTexts.clearSelection,
                onPressed: onClear,
              ),
            ],
          ),
          if (offered) ...[
            const SizedBox(height: AppSpace.s3),
            Wrap(
              spacing: AppSpace.s2,
              runSpacing: AppSpace.s2,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                ModelChoiceMenu(
                  available: available,
                  chosen: chosen,
                  onToggle: busy ? null : onToggle,
                ),
                ActionButton(
                  label: MixerTexts.splitJobs(count * ticked.length),
                  icon: Icons.call_split,
                  loading: busy,
                  onPressed: ticked.isEmpty ? null : onSplit,
                ),
              ],
            ),
            const SizedBox(height: AppSpace.s2),
            Text(MixerTexts.batchKeepsStems, style: theme.bodySmall),
          ],
          if (notice != null) ...[
            const SizedBox(height: AppSpace.s2),
            Text(notice!, style: theme.bodySmall),
          ],
        ],
      ),
    );
  }
}
