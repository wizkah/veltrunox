import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import 'mixer_texts.dart';
import 'stem_models.dart';

/// A drop-down to tick several models of those [available]. It stays open
/// while models are ticked; without [onToggle] it is disabled.
class ModelChoiceMenu extends StatelessWidget {
  const ModelChoiceMenu({
    required this.available,
    required this.chosen,
    required this.onToggle,
    super.key,
  });

  /// The names of the models that can be split with.
  final Set<String> available;
  final Set<SplitModel> chosen;
  final ValueChanged<SplitModel>? onToggle;

  List<SplitModel> get _offered => [
    for (final model in SplitModel.values)
      if (available.contains(model.name)) model,
  ];

  String _label() {
    final ticked = _offered.where(chosen.contains).toList();
    return switch (ticked) {
      [] => MixerTexts.chooseModels,
      [final one] => MixerTexts.splitModel(one),
      _ => MixerTexts.modelsChosen(ticked.length),
    };
  }

  @override
  Widget build(BuildContext context) => MenuAnchor(
    menuChildren: [
      for (final model in _offered)
        CheckboxMenuButton(
          value: chosen.contains(model),
          closeOnActivate: false,
          onChanged: onToggle == null ? null : (_) => onToggle!(model),
          child: Text(MixerTexts.splitModel(model)),
        ),
    ],
    builder: (context, menu, _) => OutlinedButton(
      onPressed: onToggle == null || _offered.isEmpty
          ? null
          : () => menu.isOpen ? menu.close() : menu.open(),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Flexible(child: Text(_label(), overflow: TextOverflow.ellipsis)),
          const SizedBox(width: AppSpace.s1),
          const Icon(Icons.arrow_drop_down),
        ],
      ),
    ),
  );
}
