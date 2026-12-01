import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../shared_ui/confirm_dialog.dart';
import '../../shared_ui/server_reason.dart';
import 'model_models.dart';
import 'model_row.dart';
import 'models_controller.dart';
import 'models_texts.dart';

/// One download with what can be asked of the server about it: a download and
/// a deletion only after a confirmation, a refusal in words.
class ModelEntry extends ConsumerWidget {
  const ModelEntry({
    required this.model,
    required this.name,
    required this.deleteMessage,
    super.key,
  });

  final AnalysisModel model;
  final String name;

  /// What deleting it means.
  final String deleteMessage;

  @override
  Widget build(BuildContext context, WidgetRef ref) => ModelRow(
    model: model,
    name: name,
    onDownload: () => _download(context, ref),
    onCancel: () => reportRefusal(
      context,
      ref.read(modelsProvider.notifier).cancel(model.id),
    ),
    onDelete: () => _delete(context, ref),
  );

  Future<void> _download(BuildContext context, WidgetRef ref) async {
    final confirmed = await ConfirmDialog.ask(
      context,
      title: ModelsTexts.downloadTitle(name),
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
    await reportRefusal(
      context,
      ref.read(modelsProvider.notifier).download(model.id),
    );
  }

  Future<void> _delete(BuildContext context, WidgetRef ref) async {
    final confirmed = await ConfirmDialog.ask(
      context,
      title: ModelsTexts.deleteTitle(name),
      message: deleteMessage,
      confirmLabel: ModelsTexts.delete,
      cancelLabel: ModelsTexts.cancel,
    );
    if (!confirmed || !context.mounted) return;
    await reportRefusal(
      context,
      ref.read(modelsProvider.notifier).delete(model.id),
    );
  }
}

/// Says in words why the server did not take a request.
Future<void> reportRefusal(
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
