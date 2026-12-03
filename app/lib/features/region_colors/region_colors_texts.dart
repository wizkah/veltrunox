import '../../shared_ui/app_language.dart';

/// User-visible texts of the region colours.
abstract final class RegionColorsTexts {
  static String get title => tr('Regionen', 'Regions');
  static String get intro => tr(
    'Eine Region bekommt die Farbe des ersten Begriffs, mit dem ihr Name '
        'beginnt. „Verse 2“ ist ein „Verse“. Die Liste gilt für alle auf '
        'diesem Server.',
    'A region takes the colour of the first term its name starts with. '
        '“Verse 2” is a “Verse”. The list applies to everybody on this server.',
  );
  static String get loading =>
      tr('Farben werden geladen …', 'Loading colours …');
  static String get failure => tr(
    'Die Farben konnten nicht geladen werden.',
    'The colours could not be loaded.',
  );
  static String get retry => tr('Erneut versuchen', 'Try again');
  static String get term => tr('Begriff', 'Term');
  static String get color => tr('Farbe', 'Colour');
  static String get chooseColor => tr('Farbe wählen', 'Choose colour');
  static String get hex => tr('Hex-Wert', 'Hex value');
  static String get hexInvalid =>
      tr('Sechs Hex-Ziffern, etwa #34D399.', 'Six hex digits, like #34D399.');
  static String get add => tr('Begriff hinzufügen', 'Add term');
  static String get remove => tr('Begriff entfernen', 'Remove term');
  static String get moveUp => tr('Nach oben', 'Move up');
  static String get moveDown => tr('Nach unten', 'Move down');
  static String get save => tr('Speichern', 'Save');
  static String get discard => tr('Verwerfen', 'Discard');
  static String get apply => tr('Übernehmen', 'Apply');
  static String get cancel => tr('Abbrechen', 'Cancel');
  static String get saved => tr('Farben gespeichert.', 'Colours saved.');
  static String get emptyTerm => tr('Bitte ausfüllen.', 'Please fill in.');
  static String get duplicateTerm =>
      tr('Diesen Begriff gibt es schon.', 'This term is already listed.');
  static String tooLong(int max) =>
      tr('Höchstens $max Zeichen.', 'At most $max characters.');
  static String failed(String reason) => tr(
    'Die Farben wurden nicht gespeichert: $reason',
    'The colours were not saved: $reason',
  );
}
