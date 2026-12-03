import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../shared_ui/activity_status.dart';
import '../../shared_ui/server_reason.dart';
import '../../shared_ui/state_notice.dart';
import 'sync_controller.dart';
import 'sync_models.dart';
import 'sync_preview_view.dart';
import 'sync_progress_view.dart';
import 'sync_report_view.dart';
import 'sync_texts.dart';

/// The sync as one dialog that follows its phase: the libraries are read, the
/// preview is decided, the run goes on, the report is shown. Closing it does not
/// stop a run; the server keeps it.
class SyncDialog extends ConsumerWidget {
  const SyncDialog({super.key});

  static Future<void> show(BuildContext context) =>
      showDialog<void>(context: context, builder: (_) => const SyncDialog());

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final controller = ref.read(syncControllerProvider.notifier);
    final state = ref.watch(syncControllerProvider);
    return Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 640, maxHeight: 720),
        child: ScaffoldMessenger(
          child: Scaffold(
            backgroundColor: Colors.transparent,
            body: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _Header(
                    title: switch (state) {
                      SyncFinished() => SyncTexts.reportTitle,
                      _ => SyncTexts.previewTitle,
                    },
                    onClose: () {
                      Navigator.of(context).pop();
                      if (state is! SyncRunning) controller.close();
                    },
                  ),
                  const SizedBox(height: 12),
                  Flexible(child: _body(context, state, controller)),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _body(
    BuildContext context,
    SyncState state,
    SyncController controller,
  ) => switch (state) {
    SyncIdle() || SyncReading() => Center(
      child: ActivityStatus(
        state: ActivityState.loading,
        label: SyncTexts.reading,
      ),
    ),
    SyncPreviewing() => SyncPreviewView(
      state: state,
      onChoose: (entry, conflict, side) async {
        final failure = await controller.choose(
          SyncChoice(
            hash: entry.hash,
            kind: conflict.kind,
            uid: conflict.uid,
            side: side,
          ),
        );
        if (failure != null && context.mounted) _say(context, failure);
      },
      onLeaveUndecided: controller.leaveUndecided,
      onStart: controller.start,
      onCancel: () {
        controller.close();
        Navigator.of(context).pop();
      },
    ),
    SyncRunning() => SyncProgressView(state: state, onStop: controller.cancel),
    SyncFinished() => SyncReportView(
      state: state,
      onClose: () {
        controller.close();
        Navigator.of(context).pop();
      },
    ),
    SyncFailed(:final reason) => StateNotice(
      message: serverReasonText(reason),
      icon: Icons.error_outline,
      tone: NoticeTone.error,
      actionLabel: controller.peerId == null ? null : SyncTexts.retry,
      onAction: controller.retry,
    ),
  };

  static void _say(BuildContext context, ServerReason reason) =>
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(SnackBar(content: Text(serverReasonText(reason))));
}

class _Header extends StatelessWidget {
  const _Header({required this.title, required this.onClose});

  final String title;
  final VoidCallback onClose;

  @override
  Widget build(BuildContext context) => Row(
    children: [
      Expanded(
        child: Semantics(
          header: true,
          child: Text(title, style: Theme.of(context).textTheme.titleLarge),
        ),
      ),
      IconButton(
        tooltip: SyncTexts.close,
        icon: const Icon(Icons.close),
        onPressed: onClose,
      ),
    ],
  );
}
