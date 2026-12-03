import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/activity_status.dart';
import '../../shared_ui/app_icon_button.dart';
import 'library_texts.dart';
import 'upload_controller.dart';
import 'upload_state.dart';

/// How many refused files the summary of a batch names.
const _failuresShown = 3;

/// Whether the files are on the machine of the application's own server.
/// Overridden at the application root.
final localFilesProvider = Provider<bool>((ref) => false);

/// Chooses audio files and sends them to the server, or imports them where
/// they are on the server's own machine. [compact] shows the icon only, with
/// the words as its tooltip.
class UploadButton extends ConsumerWidget {
  const UploadButton({this.compact = false, super.key});

  final bool compact;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final sending = ref.watch(uploadControllerProvider) is UploadSending;
    final local = ref.watch(localFilesProvider);
    final label = LibraryTexts.upload(local: local);
    final icon = local ? Icons.library_add_outlined : Icons.upload_file;
    final onPressed = sending
        ? null
        : ref.read(uploadControllerProvider.notifier).chooseAndUpload;
    return compact
        ? AppIconButton(tooltip: label, icon: icon, onPressed: onPressed)
        : ActionButton(
            label: label,
            icon: icon,
            kind: ActionKind.secondary,
            onPressed: onPressed,
          );
  }
}

/// What the upload is doing: sending, done or failed; nothing while idle.
class UploadStatus extends ConsumerWidget {
  const UploadStatus({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final state = ref.watch(uploadControllerProvider);
    final status = _status(
      state,
      ref.read(uploadControllerProvider.notifier).dismiss,
      local: ref.watch(localFilesProvider),
    );
    if (status.isEmpty) return const SizedBox.shrink();
    return Wrap(
      spacing: AppSpace.s3,
      runSpacing: AppSpace.s2,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: status,
    );
  }

  static List<Widget> _status(
    UploadState state,
    VoidCallback dismiss, {
    required bool local,
  }) {
    final status = switch (state) {
      UploadIdle() => null,
      UploadSending(
        :final fileName,
        :final position,
        :final total,
        :final percent,
      ) =>
        ActivityStatus(
          state: ActivityState.loading,
          label: LibraryTexts.uploading(
            fileName,
            position: position,
            total: total,
            percent: percent,
            local: local,
          ),
        ),
      UploadBatchDone(:final uploaded, :final existing, :final failures) =>
        ActivityStatus(
          state: failures.isEmpty ? ActivityState.success : ActivityState.error,
          label: [
            LibraryTexts.uploadSummary(
              uploaded: uploaded,
              existing: existing,
              failed: failures.length,
              local: local,
            ),
            for (final failure in failures.take(_failuresShown))
              LibraryTexts.uploadFailed(failure.fileName, failure.reason),
          ].join('\n'),
        ),
      UploadDone(:final title, :final existing) => ActivityStatus(
        state: ActivityState.success,
        label: existing
            ? LibraryTexts.uploadedAlready(title)
            : LibraryTexts.uploaded(title, local: local),
      ),
      UploadFailed(:final fileName, :final reason) => ActivityStatus(
        state: ActivityState.error,
        label: LibraryTexts.uploadFailed(fileName, reason),
      ),
    };
    if (status == null) return const [];
    return [
      status,
      if (state is! UploadSending)
        IconButton(
          tooltip: LibraryTexts.uploadDismiss,
          icon: const Icon(Icons.close),
          onPressed: dismiss,
        ),
    ];
  }
}
