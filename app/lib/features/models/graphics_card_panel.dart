import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import 'model_entry.dart';
import 'model_models.dart';
import 'models_controller.dart';
import 'models_state_view.dart';
import 'models_texts.dart';

/// The graphics card of the server's machine, for the admin: the switch, and
/// the libraries it needs. A section of the settings.
class GraphicsCardPanel extends ConsumerWidget {
  const GraphicsCardPanel({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) => ModelsStateView(
    builder: (list) {
      final card = list.graphicsCard;
      if (card == null) return const SizedBox.shrink();
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: Text(ModelsTexts.useGraphicsCard),
            subtitle: Text(
              card.ready
                  ? ModelsTexts.graphicsCardHint
                  : ModelsTexts.graphicsCardMissing,
            ),
            value: card.ready && card.enabled,
            onChanged: card.ready
                ? (value) => reportRefusal(
                    context,
                    ref.read(modelsProvider.notifier).useGraphicsCard(value),
                  )
                : null,
          ),
          for (final model in list.models)
            if (model.id == graphicsCardLibraries)
              ModelEntry(
                model: model,
                name: ModelsTexts.graphicsCardLibrariesName,
                deleteMessage: ModelsTexts.graphicsCardDeleteMessage,
              ),
        ],
      );
    },
  );
}
