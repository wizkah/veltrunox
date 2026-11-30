import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/activity_status.dart';
import '../../shared_ui/confirm_dialog.dart';
import '../../shared_ui/server_reason.dart';
import 'model_models.dart';
import 'model_row.dart';
import 'models_controller.dart';
import 'models_texts.dart';

/// The models of the analysis, for the admin: download, cancel and delete.
/// Opened from the account menu; it is not a place in the navigation.
class ModelsDialog extends ConsumerWidget {
  const ModelsDialog({required this.nameOf, super.key});

  /// What a model is called, by its name on the server.
  final String Function(String id) nameOf;

  static Future<void> show(
    BuildContext context, {
    required String Function(String id) nameOf,
  }) => showDialog<void>(
    context: context,
    builder: (_) => ModelsDialog(nameOf: nameOf),
  );

  Future<void> _download(
    BuildContext context,
    WidgetRef ref,
    AnalysisModel model,
  ) async {
    final confirmed = await ConfirmDialog.ask(
      context,
      title: ModelsTexts.downloadTitle(nameOf(model.id)),
      message: ModelsTexts.downloadMessage(
        model.bytes,
        model.source,
        model.terms,
      ),
      confirmLabel: ModelsTexts.download,
      cancelLabel: ModelsTexts.cancel,
      destructive: false,
    );
    if (!confirmed || !context.mounted) return;
    await _report(
      context,
      ref.read(modelsProvider.notifier).download(model.id),
    );
  }

  Future<void> _delete(
    BuildContext context,
    WidgetRef ref,
    AnalysisModel model,
  ) async {
    final confirmed = await ConfirmDialog.ask(
      context,
      title: ModelsTexts.deleteTitle(nameOf(model.id)),
      message: ModelsTexts.deleteMessage,
      confirmLabel: ModelsTexts.delete,
      cancelLabel: ModelsTexts.cancel,
    );
    if (!confirmed || !context.mounted) return;
    await _report(context, ref.read(modelsProvider.notifier).delete(model.id));
  }

  /// Says in words why the server did not take a request.
  Future<void> _report(
    BuildContext context,
    Future<ServerReason?> request,
  ) async {
    final messenger = ScaffoldMessenger.of(context);
    final failure = await request;
    if (failure == null || !messenger.mounted) return;
    messenger
      ..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(serverReasonText(failure))));
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) => Dialog(
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 640, maxHeight: 720),
      // Its own messenger and scaffold keep messages inside the dialog.
      child: ScaffoldMessenger(
        child: Scaffold(
          backgroundColor: Colors.transparent,
          body: Padding(
            padding: const EdgeInsets.all(AppSpace.s4),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                const _Header(),
                Flexible(
                  child: switch (ref.watch(modelsProvider)) {
                    AsyncData(:final value) => Builder(
                      builder: (context) => _content(context, ref, value),
                    ),
                    AsyncError() => _Failed(
                      onRetry: () => ref.invalidate(modelsProvider),
                    ),
                    _ => Center(
                      child: ActivityStatus(
                        state: ActivityState.loading,
                        label: ModelsTexts.loading,
                      ),
                    ),
                  },
                ),
              ],
            ),
          ),
        ),
      ),
    ),
  );

  Widget _content(BuildContext context, WidgetRef ref, ModelList list) =>
      ListView(
        shrinkWrap: true,
        children: [
          Text(ModelsTexts.intro),
          for (final model in list.models)
            ModelRow(
              model: model,
              name: nameOf(model.id),
              onDownload: () => _download(context, ref, model),
              onCancel: () => _report(
                context,
                ref.read(modelsProvider.notifier).cancel(model.id),
              ),
              onDelete: () => _delete(context, ref, model),
            ),
        ],
      );
}

class _Header extends StatelessWidget {
  const _Header();

  @override
  Widget build(BuildContext context) => Row(
    children: [
      Expanded(
        child: Semantics(
          header: true,
          child: Text(
            ModelsTexts.title,
            style: Theme.of(context).textTheme.titleLarge,
          ),
        ),
      ),
      IconButton(
        tooltip: ModelsTexts.close,
        icon: const Icon(Icons.close),
        onPressed: () => Navigator.of(context).pop(),
      ),
    ],
  );
}

class _Failed extends StatelessWidget {
  const _Failed({required this.onRetry});

  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    children: [
      Text(ModelsTexts.failure),
      const SizedBox(height: AppSpace.s3),
      ActionButton(label: ModelsTexts.retry, onPressed: onRetry),
    ],
  );
}
