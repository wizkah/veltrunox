import '../../shared_ui/app_language.dart';
import 'stem_models.dart';

/// User-visible texts of the stems and their mix.
abstract final class MixerTexts {
  static String preparingStems(int percent) => tr(
    'Spuren werden vorbereitet … $percent %',
    'Preparing stems … $percent %',
  );
  static String get none => tr(
    'Diese Aufnahme hat noch keine Spuren.',
    'This recording has no stems yet.',
  );
  static String get loading => tr('Spuren werden geladen …', 'Loading stems …');
  static String get split => tr('Aufteilen', 'Split');
  static String recordingsChosen(int count) =>
      tr('$count Aufnahmen ausgewählt', '$count recordings selected');
  static String get clearSelection => tr('Auswahl aufheben', 'Clear selection');
  static String get chooseModels => tr('Modelle wählen', 'Choose models');
  static String modelsChosen(int count) =>
      tr('$count Modelle', '$count models');

  /// "Split" for several recordings; [jobs] is one per recording and model.
  static String splitJobs(int jobs) => jobs == 0
      ? split
      : tr('Aufteilen ($jobs Aufträge)', 'Split ($jobs jobs)');

  /// "Create regions" for several recordings, when nothing is split.
  static String regionsJobs(int jobs) =>
      tr('Regionen erstellen ($jobs Aufträge)', 'Create regions ($jobs jobs)');
  static String withRegions(String models) =>
      tr('$models + Regionen', '$models + regions');
  static String get batchRegions => tr(
    'Regionen entstehen aus Spuren mit Schlagzeug, Bass und Gesang (4 oder 6 '
        'Spuren), nach dem Aufteilen; Aufnahmen ohne solche werden '
        'übersprungen.',
    'Regions come from stems with drums, bass and vocals (4 or 6 stems), '
        'after splitting; recordings without them are skipped.',
  );
  static String get batchKeepsStems => tr(
    'Ein Auftrag je Aufnahme und Modell; sie laufen nacheinander. Wo es '
        'Spuren des Modells schon gibt, wird nichts ersetzt.',
    'One job per recording and model; they run one after another. Where '
        'stems of the model exist, nothing is replaced.',
  );

  /// What came of queuing several splits.
  static String batchQueued({
    required int queued,
    required int skipped,
    required int failed,
    int withoutStems = 0,
  }) {
    final de = [
      '$queued ${queued == 1 ? 'Auftrag' : 'Aufträge'} eingereiht',
      if (skipped > 0) '$skipped übersprungen (Spuren schon vorhanden)',
      if (withoutStems > 0)
        '$withoutStems ohne Regionen (keine 4 oder 6 Spuren)',
      if (failed > 0) '$failed abgelehnt',
    ];
    final en = [
      '$queued ${queued == 1 ? 'job' : 'jobs'} queued',
      if (skipped > 0) '$skipped skipped (stems exist)',
      if (withoutStems > 0) '$withoutStems without regions (no 4 or 6 stems)',
      if (failed > 0) '$failed refused',
    ];
    return tr(de.join(', '), en.join(', '));
  }

  /// Why "Split" is disabled; [downloadable] points to where a model is got.
  static String noSplitModel({required bool downloadable}) => downloadable
      ? tr(
          'Aufteilen braucht ein Modell. Lade eines in den Einstellungen '
              'unter „Modelle“.',
          'Splitting needs a model. Download one under “Models” in the '
              'settings.',
        )
      : tr(
          'Auf dem Server ist kein Trennmodell installiert.',
          'No separation model is installed on the server.',
        );
  static String splitModel(SplitModel model) {
    final four = tr('4 Spuren', '4 stems');
    final six = tr(
      '6 Spuren, mit Gitarre und Klavier',
      '6 stems, with guitar and piano',
    );
    return switch (model) {
      SplitModel.demucs4 => 'Demucs: $four',
      SplitModel.demucs6 => 'Demucs: $six',
      SplitModel.bs4 => 'BS-RoFormer: $four',
      SplitModel.sw6 => 'BS-RoFormer: $six',
      SplitModel.mel4 => 'Mel-Band RoFormer: $four',
      SplitModel.vocals => tr(
        'Mel-Band RoFormer: Gesang und Rest',
        'Mel-Band RoFormer: vocals and the rest',
      ),
    };
  }

  /// A model of the analysis by its name on the server.
  static String modelName(String id) => id == 'structure'
      ? tr('Songstruktur (für Regionen)', 'Song structure (for regions)')
      : setName(id);

  /// [set] is the name of its model, or `imported`.
  static String setName(String set) {
    for (final model in SplitModel.values) {
      if (model.name == set) return splitModel(model);
    }
    return set == 'imported' ? tr('Importiert', 'Imported') : set;
  }

  static String get deleteSet =>
      tr('Diese Spuren löschen', 'Delete these stems');
  static String get deleteTitle => tr('Spuren löschen?', 'Delete the stems?');
  static String deleteMessage(String set) => tr(
    '„$set“ wird gelöscht. Die anderen Spuren und die Regionen bleiben.',
    '"$set" is deleted. The other stems and the regions stay.',
  );
  static String get delete => tr('Löschen', 'Delete');
  static String splitting(int percent) => percent == 0
      ? tr('Wird aufgeteilt …', 'Splitting …')
      : tr('Wird aufgeteilt ($percent %)', 'Splitting ($percent %)');
  static String get createRegions => tr('Regionen erstellen', 'Create regions');
  static String creatingRegions(int percent) => percent == 0
      ? tr('Regionen werden erstellt …', 'Creating regions …')
      : tr(
          'Regionen werden erstellt ($percent %)',
          'Creating regions ($percent %)',
        );
  static String get regionsCreated =>
      tr('Die Regionen stehen im Player.', 'The regions are in the player.');
  static String get import => tr('Importieren', 'Import');
  static String get export => tr('Exportieren', 'Export');
  static String get cancel => tr('Abbrechen', 'Cancel');
  static String get replaceTitle =>
      tr('Spuren ersetzen?', 'Replace the stems?');
  static String get replaceMessage => tr(
    'Spuren desselben Modells im Paket ersetzen die vorhandenen; die '
        'anderen bleiben. Die Mischung wird zurückgesetzt.',
    'Stems of the same model in the package replace the existing ones; the '
        'others stay. The mix is reset.',
  );
  static String get replace => tr('Ersetzen', 'Replace');
  static String imported(String title, int stems, int regions) => tr(
    '„$title“: $stems Spuren importiert, $regions Regionen hinzugefügt.',
    '"$title": $stems stems imported, $regions regions added.',
  );
  static String get exported => tr('Gespeichert', 'Saved');
  static String volumeOf(String name) =>
      tr('Lautstärke $name', 'Volume of $name');
  static String soloOf(String name) => tr('Solo $name', 'Solo $name');
  static String muteOf(String name) => tr('Stumm $name', 'Mute $name');
  static String get muted => tr('stumm', 'muted');
  static String get notInSolo => tr('nicht im Solo', 'not soloed');
  static String get toStemsPage => tr('Zu den Spuren', 'To the stems');
  static String get zoomIn => tr('Hineinzoomen', 'Zoom in');
  static String get zoomOut => tr('Herauszoomen', 'Zoom out');
  static String get fit => tr('Ganze Aufnahme zeigen', 'Fit whole recording');
}
