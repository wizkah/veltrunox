import 'package:material_ui/material_ui.dart';

import 'settings_texts.dart';

/// Opens the settings.
class SettingsButton extends StatelessWidget {
  const SettingsButton({required this.onPressed, super.key});

  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) => IconButton(
    tooltip: SettingsTexts.title,
    icon: const Icon(Icons.settings_outlined),
    onPressed: onPressed,
  );
}
