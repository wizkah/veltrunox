import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import 'mixer_texts.dart';
import 'stem_models.dart';

/// A drop-down to tick several models of those [available] and, if
/// [regionsOffered], creating regions. It stays open while entries are
/// ticked; without [onToggle] it is disabled.
class ModelChoiceMenu extends StatelessWidget {
  const ModelChoiceMenu({
    required this.available,
    required this.chosen,
    required this.onToggle,
    this.regionsOffered = false,
    this.regions = false,
    this.onToggleRegions,
    super.key,
  });

  /// The names of the models that can be split with.
  final Set<String> available;
  final Set<SplitModel> chosen;
  final ValueChanged<SplitModel>? onToggle;
  final bool regionsOffered;
  final bool regions;
  final VoidCallback? onToggleRegions;

  List<SplitModel> get _offered => [
    for (final model in SplitModel.values)
      if (available.contains(model.name)) model,
  ];

  String _label() {
    final ticked = _offered.where(chosen.contains).toList();
    final withRegions = regionsOffered && regions;
    return switch (ticked) {
      [] when withRegions => MixerTexts.createRegions,
      [] => MixerTexts.chooseModels,
      [final one] when withRegions => MixerTexts.withRegions(
        MixerTexts.splitModel(one),
      ),
      [final one] => MixerTexts.splitModel(one),
      _ when withRegions => MixerTexts.withRegions(
        MixerTexts.modelsChosen(ticked.length),
      ),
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
      if (regionsOffered) ...[
        if (_offered.isNotEmpty) const Divider(),
        CheckboxMenuButton(
          value: regions,
          closeOnActivate: false,
          onChanged: onToggleRegions == null ? null : (_) => onToggleRegions!(),
          child: Text(MixerTexts.createRegions),
        ),
      ],
    ],
    builder: (context, menu, _) => OutlinedButton(
      onPressed: onToggle == null || (_offered.isEmpty && !regionsOffered)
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
