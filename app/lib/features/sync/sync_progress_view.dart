import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/activity_status.dart';
import 'sync_controller.dart';
import 'sync_texts.dart';

/// The run: how many recordings are done, which one is next, and a way to stop
/// it after the recording in progress.
class SyncProgressView extends StatelessWidget {
  const SyncProgressView({
    required this.state,
    required this.onStop,
    super.key,
  });

  final SyncRunning state;
  final VoidCallback onStop;

  @override
  Widget build(BuildContext context) {
    final progress = state.progress;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ActivityStatus(
          state: progress.total > 0
              ? ActivityState.progress
              : ActivityState.loading,
          progress: progress.total > 0 ? progress.done / progress.total : null,
          label: progress.total > 0
              ? '${SyncTexts.running}: ${SyncTexts.progress(progress.done, progress.total)}'
              : SyncTexts.running,
        ),
        if (progress.current != null)
          Text(SyncTexts.current(progress.current!)),
        if (state.stopping) Text(SyncTexts.stopping),
        const SizedBox(height: AppSpace.s3),
        Align(
          alignment: Alignment.centerRight,
          child: ActionButton(
            label: SyncTexts.stop,
            kind: ActionKind.secondary,
            onPressed: state.stopping ? null : onStop,
          ),
        ),
      ],
    );
  }
}
