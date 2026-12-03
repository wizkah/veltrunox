import 'package:material_ui/material_ui.dart';

import '../design/tokens/app_geometry.dart';
import 'settings_texts.dart';

/// One part of the settings: a tab with its name, its icon and its content.
typedef SettingsSection = ({String title, IconData icon, Widget content});

/// The settings: one tab for each section the caller has for this person,
/// also for a single one, so that it is named. Opened from the top bar; it is
/// not a place in the navigation.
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

  /// Turns to the section called [title], from inside the dialog. Does nothing
  /// if the dialog has no such section.
  static void select(BuildContext context, String title) {
    final scope = context.dependOnInheritedWidgetOfExactType<_SettingsScope>();
    final index =
        scope?.sections.indexWhere((section) => section.title == title) ?? -1;
    if (index < 0) return;
    DefaultTabController.maybeOf(context)?.animateTo(index);
  }

  @override
  Widget build(BuildContext context) => Dialog(
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 720, maxHeight: 760),
      // Its own messenger and scaffold keep messages inside the dialog.
      child: ScaffoldMessenger(
        child: Scaffold(
          backgroundColor: Colors.transparent,
          body: _SettingsScope(
            sections: sections,
            child: DefaultTabController(
              length: sections.length,
              child: Padding(
                padding: const EdgeInsets.all(AppSpace.s4),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    const _Header(),
                    _Tabs(sections),
                    const SizedBox(height: AppSpace.s3),
                    Expanded(
                      child: TabBarView(
                        children: [
                          for (final section in sections)
                            SingleChildScrollView(child: section.content),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  );
}

/// Lets a section turn to another one ([SettingsDialog.select]).
class _SettingsScope extends InheritedWidget {
  const _SettingsScope({required this.sections, required super.child});

  final List<SettingsSection> sections;

  @override
  bool updateShouldNotify(_SettingsScope oldWidget) =>
      sections != oldWidget.sections;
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

class _Tabs extends StatelessWidget {
  const _Tabs(this.sections);

  final List<SettingsSection> sections;

  @override
  Widget build(BuildContext context) => TabBar(
    isScrollable: true,
    tabAlignment: TabAlignment.start,
    tabs: [
      for (final section in sections)
        Tab(
          height: AppSize.touchTarget,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(section.icon, size: AppSpace.s4 + AppSpace.s1),
              const SizedBox(width: AppSpace.s2),
              Text(section.title),
            ],
          ),
        ),
    ],
  );
}
