import 'package:material_ui/material_ui.dart';

import '../design/tokens/app_geometry.dart';
import 'settings_texts.dart';

/// One part of the settings.
typedef SettingsSection = ({String title, Widget content});

/// The settings: the sections the caller has for this person, one below the
/// other. Opened from the top bar; it is not a place in the navigation.
class SettingsDialog extends StatelessWidget {
  const SettingsDialog({required this.sections, super.key});

  final List<SettingsSection> sections;

  static Future<void> show(
    BuildContext context, {
    required List<SettingsSection> sections,
  }) => showDialog<void>(
    context: context,
    builder: (_) => SettingsDialog(sections: sections),
  );

  @override
  Widget build(BuildContext context) => Dialog(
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
                  child: SingleChildScrollView(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        for (final section in sections) _Section(section),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    ),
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
            SettingsTexts.title,
            style: Theme.of(context).textTheme.titleLarge,
          ),
        ),
      ),
      IconButton(
        tooltip: SettingsTexts.close,
        icon: const Icon(Icons.close),
        onPressed: () => Navigator.of(context).pop(),
      ),
    ],
  );
}

class _Section extends StatelessWidget {
  const _Section(this.section);

  final SettingsSection section;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: AppSpace.s4),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: Text(
            section.title,
            style: Theme.of(context).textTheme.titleMedium,
          ),
        ),
        const SizedBox(height: AppSpace.s3),
        section.content,
      ],
    ),
  );
}
