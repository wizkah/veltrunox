import 'package:material_ui/material_ui.dart';

import 'model_entry.dart';
import 'model_models.dart';
import 'models_state_view.dart';
import 'models_texts.dart';

/// The models of the analysis, for the admin: download, cancel and delete. A
/// section of the settings; messages go to the messenger around it.
class ModelsPanel extends StatelessWidget {
  const ModelsPanel({required this.nameOf, super.key});

  /// What a model is called, by its name on the server.
  final String Function(String id) nameOf;

  @override
  Widget build(BuildContext context) => ModelsStateView(
    builder: (list) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(ModelsTexts.intro),
        for (final model in list.models)
          if (model.id != graphicsCardLibraries)
            ModelEntry(
              model: model,
              name: nameOf(model.id),
              deleteMessage: ModelsTexts.deleteMessage,
            ),
      ],
    ),
  );
}
