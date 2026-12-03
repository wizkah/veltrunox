import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import 'sync_controller.dart';
import 'sync_models.dart';
import 'sync_outcome_row.dart';
import 'sync_texts.dart';

/// What the sync would do, with the notices a person must see before confirming:
/// that a first sync removes nothing, how many recordings are removed, that the
/// clocks differ, and the conflicts still open.
class SyncPreviewView extends StatelessWidget {
  const SyncPreviewView({
    required this.state,
    required this.onChoose,
    required this.onLeaveUndecided,
    required this.onStart,
    required this.onCancel,
    super.key,
  });

  final SyncPreviewing state;
  final void Function(PreviewEntry entry, SyncConflict conflict, SyncSide side)
  onChoose;
  final void Function(bool leave) onLeaveUndecided;
  final VoidCallback onStart;
  final VoidCallback onCancel;

  @override
  Widget build(BuildContext context) {
    final preview = state.preview;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Flexible(
          child: ListView(
            shrinkWrap: true,
            children: [
              if (preview.firstSync) _Notice(text: SyncTexts.firstSync),
              if (preview.clockLarge)
                _Notice(
                  text: SyncTexts.clockWarning(
                    (preview.clockOffsetMs.abs() / 1000).round(),
                  ),
                  warning: true,
                ),
              if (preview.removals > 0)
                _Notice(
                  text: SyncTexts.removals(
                    preview.removalsHere,
                    preview.removalsOnPeer,
                  ),
                  warning: true,
                ),
              if (preview.isEmpty) Text(SyncTexts.nothingToDo),
              for (final entry in preview.entries)
                SyncOutcomeRow(
                  entry: entry,
                  enabled: !state.busy,
                  onChoose: (conflict, side) => onChoose(entry, conflict, side),
                ),
              if (preview.unchanged > 0)
                Padding(
                  padding: const EdgeInsets.only(top: AppSpace.s2),
                  child: Text(
                    SyncTexts.unchanged(preview.unchanged),
                    style: const TextStyle(color: AppColors.textSecondary),
                  ),
                ),
            ],
          ),
        ),
        if (preview.undecided > 0) ...[
          const SizedBox(height: AppSpace.s2),
          Text(SyncTexts.undecided(preview.undecided)),
          CheckboxListTile(
            contentPadding: EdgeInsets.zero,
            controlAffinity: ListTileControlAffinity.leading,
            value: state.leaveUndecided,
            onChanged: (value) => onLeaveUndecided(value ?? false),
            title: Text(SyncTexts.leaveUndecided),
          ),
        ],
        const SizedBox(height: AppSpace.s3),
        Row(
          mainAxisAlignment: MainAxisAlignment.end,
          children: [
            ActionButton(
              label: SyncTexts.cancel,
              kind: ActionKind.secondary,
              onPressed: onCancel,
            ),
            const SizedBox(width: AppSpace.s2),
            ActionButton(
              label: SyncTexts.apply,
              loading: state.busy,
              onPressed: state.canStart ? onStart : null,
            ),
          ],
        ),
      ],
    );
  }
}

class _Notice extends StatelessWidget {
  const _Notice({required this.text, this.warning = false});

  final String text;
  final bool warning;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: AppSpace.s2),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Icon(
          warning ? Icons.warning_amber : Icons.info_outline,
          size: AppSpace.s4,
          color: warning ? AppColors.warning : null,
        ),
        const SizedBox(width: AppSpace.s2),
        Expanded(child: Text(text)),
      ],
    ),
  );
}
