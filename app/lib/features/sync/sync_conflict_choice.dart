import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// One conflict: the two values with their change times, and a choice of the
/// side that wins. The side with the later change comes preselected; where the
/// times cannot tell, nothing is, and the person has to choose.
class SyncConflictChoice extends StatelessWidget {
  const SyncConflictChoice({
    required this.conflict,
    required this.onChoose,
    this.enabled = true,
    super.key,
  });

  final SyncConflict conflict;
  final void Function(SyncSide side) onChoose;
  final bool enabled;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(vertical: AppSpace.s2),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          SyncTexts.conflictKind(conflict.kind),
          style: Theme.of(context).textTheme.labelLarge,
        ),
        if (conflict.chosen == null)
          Text(
            SyncTexts.undecidedMark,
            style: const TextStyle(color: AppColors.warning),
          ),
        const SizedBox(height: AppSpace.s1),
        _Value(
          side: SyncSide.local,
          label: SyncTexts.hereValue,
          text: conflict.local,
          changedMs: conflict.localChangedMs,
          conflict: conflict,
          enabled: enabled,
          onChoose: onChoose,
          keep: SyncTexts.keepHere,
        ),
        _Value(
          side: SyncSide.remote,
          label: SyncTexts.otherValue,
          text: conflict.remote,
          changedMs: conflict.remoteChangedMs,
          conflict: conflict,
          enabled: enabled,
          onChoose: onChoose,
          keep: SyncTexts.keepOther,
        ),
      ],
    ),
  );
}

class _Value extends StatelessWidget {
  const _Value({
    required this.side,
    required this.label,
    required this.text,
    required this.changedMs,
    required this.conflict,
    required this.enabled,
    required this.onChoose,
    required this.keep,
  });

  final SyncSide side;
  final String label;
  final String text;
  final int? changedMs;
  final SyncConflict conflict;
  final bool enabled;
  final void Function(SyncSide side) onChoose;
  final String keep;

  @override
  Widget build(BuildContext context) {
    final chosen = conflict.chosen == side;
    final detail = [
      if (changedMs != null && changedMs! > 0) SyncTexts.changedAt(changedMs!),
      if (conflict.preselected == side) SyncTexts.laterMark,
    ].join(' · ');
    return Semantics(
      inMutuallyExclusiveGroup: true,
      checked: chosen,
      child: InkWell(
        onTap: enabled ? () => onChoose(side) : null,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: AppSize.touchTarget),
          child: Row(
            children: [
              Icon(
                chosen ? Icons.radio_button_checked : Icons.radio_button_off,
                size: AppSpace.s4,
              ),
              const SizedBox(width: AppSpace.s2),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text('$label: $text'),
                    Text(
                      detail.isEmpty ? keep : '$detail · $keep',
                      style: const TextStyle(color: AppColors.textSecondary),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
