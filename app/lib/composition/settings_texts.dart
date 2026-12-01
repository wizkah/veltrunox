import '../shared_ui/app_language.dart';

/// User-visible texts of the settings around their sections.
abstract final class SettingsTexts {
  static String get title => tr('Einstellungen', 'Settings');
  static String get close => tr('Schließen', 'Close');
}
