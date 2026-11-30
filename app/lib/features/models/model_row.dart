import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/activity_status.dart';
import '../../shared_ui/server_reason.dart';
import 'model_models.dart';
import 'models_texts.dart';

/// One model: what it is, where it comes from, its terms, where it stands and
/// what can be done with it.
class ModelRow extends StatelessWidget {
  const ModelRow({
    required this.model,
    required this.name,
    required this.onDownload,
    required this.onCancel,
    required this.onDelete,
    super.key,
  });

  final AnalysisModel model;
  final String name;
  final VoidCallback onDownload;
  final VoidCallback onCancel;
  final VoidCallback onDelete;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(vertical: AppSpace.s3),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          '$name · ${ModelsTexts.size(model.bytes)}',
          style: Theme.of(context).textTheme.titleSmall,
        ),
        Text(
          ModelsTexts.source(model.source),
          style: const TextStyle(color: AppColors.textSecondary),
        ),
        Text(
          ModelsTexts.terms(model.terms),
          style: const TextStyle(color: AppColors.textSecondary),
        ),
        const SizedBox(height: AppSpace.s2),
        Wrap(
          spacing: AppSpace.s3,
          runSpacing: AppSpace.s2,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [_status(), _action()],
        ),
      ],
    ),
  );

  Widget _status() => switch (model.state) {
    ModelNotInstalled() => ActivityStatus(
      state: ActivityState.idle,
      label: ModelsTexts.notInstalled,
    ),
    ModelDownloading(:final received) => ActivityStatus(
      state: ActivityState.progress,
      progress: received / model.bytes,
      label: ModelsTexts.downloading(received, model.bytes),
    ),
    ModelInstalled() => ActivityStatus(
      state: ActivityState.success,
      label: ModelsTexts.installed,
    ),
    ModelFailed(:final code) => ActivityStatus(
      state: ActivityState.error,
      label: serverReasonText(ServerReason(code)),
    ),
  };

  Widget _action() => switch (model.state) {
    ModelDownloading() => ActionButton(
      label: ModelsTexts.cancel,
      kind: ActionKind.secondary,
      onPressed: onCancel,
    ),
    ModelInstalled() => ActionButton(
      label: ModelsTexts.delete,
      icon: Icons.delete_outline,
      kind: ActionKind.secondary,
      onPressed: onDelete,
    ),
    ModelNotInstalled() || ModelFailed() => ActionButton(
      label: ModelsTexts.download,
      icon: Icons.download,
      onPressed: onDownload,
    ),
  };
}
