import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import 'sync_conflict_choice.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// One recording of the preview: what happens to it, with its conflicts to
/// decide. A removal is marked in words and by its icon, not by colour alone.
class SyncOutcomeRow extends StatelessWidget {
  const SyncOutcomeRow({
    required this.entry,
    required this.onChoose,
    this.enabled = true,
    super.key,
  });

  final PreviewEntry entry;

  /// Chooses the side that wins in one conflict of this recording.
  final void Function(SyncConflict conflict, SyncSide side) onChoose;
  final bool enabled;

  bool get _removal =>
      entry.kind == PreviewKind.removedHere ||
      entry.kind == PreviewKind.removedOnPeer;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(vertical: AppSpace.s2),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Icon(
              _removal ? Icons.delete_outline : _icon,
              size: AppSpace.s4,
              color: _removal ? AppColors.warning : null,
            ),
            const SizedBox(width: AppSpace.s2),
            Expanded(
              child: Text(
                entry.title,
                style: Theme.of(context).textTheme.titleSmall,
              ),
            ),
          ],
        ),
        Text(
          SyncTexts.kind(entry.kind),
          style: TextStyle(
            color: _removal ? AppColors.warning : AppColors.textSecondary,
          ),
        ),
        if (entry.kind == PreviewKind.changes) ...[
          if (entry.toPeer + entry.fromPeer > 0)
            Text(SyncTexts.changes(entry.toPeer, entry.fromPeer)),
          if (entry.stemSetsDiffer.isNotEmpty)
            Text(SyncTexts.differs(entry.stemSetsDiffer)),
          for (final conflict in entry.conflicts)
            SyncConflictChoice(
              conflict: conflict,
              enabled: enabled,
              onChoose: (side) => onChoose(conflict, side),
            ),
        ],
      ],
    ),
  );

  IconData get _icon => switch (entry.kind) {
    PreviewKind.toPeer => Icons.upload,
    PreviewKind.fromPeer => Icons.download,
    PreviewKind.changes => Icons.compare_arrows,
    PreviewKind.removedHere ||
    PreviewKind.removedOnPeer => Icons.delete_outline,
  };
}
