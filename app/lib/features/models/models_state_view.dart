import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/activity_status.dart';
import 'model_models.dart';
import 'models_controller.dart';
import 'models_texts.dart';

/// Shows what [builder] makes of the server's list, or that it is being read or
/// could not be.
class ModelsStateView extends ConsumerWidget {
  const ModelsStateView({required this.builder, super.key});

  final Widget Function(ModelList list) builder;

  @override
  Widget build(BuildContext context, WidgetRef ref) =>
      switch (ref.watch(modelsProvider)) {
        AsyncData(:final value) => builder(value),
        AsyncError() => _Failed(onRetry: () => ref.invalidate(modelsProvider)),
        _ => Center(
          child: ActivityStatus(
            state: ActivityState.loading,
            label: ModelsTexts.loading,
          ),
        ),
      };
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
