import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/activity_status.dart';
import 'sync_controller.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// How the run ended: whether the sync is complete, and for each recording
/// whether it was done, skipped or failed, with the reason in words.
class SyncReportView extends StatelessWidget {
  const SyncReportView({required this.state, required this.onClose, super.key});

  final SyncFinished state;
  final VoidCallback onClose;

  @override
  Widget build(BuildContext context) {
    final report = state.report;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Flexible(
          child: ListView(
            shrinkWrap: true,
            children: [
              if (report == null)
                ActivityStatus(
                  state: ActivityState.error,
                  label: state.error ?? SyncTexts.runFailed,
                )
              else ...[
                ActivityStatus(
                  state: report.completed
                      ? ActivityState.success
                      : ActivityState.error,
                  label: report.cancelled
                      ? SyncTexts.stopped
                      : report.completed
                      ? SyncTexts.completed
                      : SyncTexts.incomplete,
                ),
                if (report.closingError != null)
                  Text(SyncTexts.closingError(report.closingError!)),
                const SizedBox(height: AppSpace.s2),
                for (final item in report.items) _ItemLine(item: item),
              ],
            ],
          ),
        ),
        const SizedBox(height: AppSpace.s3),
        Align(
          alignment: Alignment.centerRight,
          child: ActionButton(label: SyncTexts.close, onPressed: onClose),
        ),
      ],
    );
  }
}

class _ItemLine extends StatelessWidget {
  const _ItemLine({required this.item});

  final ItemReport item;

  @override
  Widget build(BuildContext context) {
    final (icon, label, color) = switch (item.outcome) {
      ItemOutcome.done => (
        Icons.check_circle_outline,
        SyncTexts.done,
        AppColors.success,
      ),
      ItemOutcome.skipped => (
        Icons.remove_circle_outline,
        SyncTexts.skipped,
        AppColors.textSecondary,
      ),
      ItemOutcome.failed => (
        Icons.error_outline,
        SyncTexts.failed,
        AppColors.error,
      ),
    };
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: AppSpace.s1),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Icon(icon, size: AppSpace.s4, color: color),
          const SizedBox(width: AppSpace.s2),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text('${item.title} · $label'),
                if (item.reason != null)
                  Text(
                    item.reason!,
                    style: const TextStyle(color: AppColors.textSecondary),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
