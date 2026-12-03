import '../../shared_ui/app_language.dart';

/// User-visible texts of the models of the analysis.
abstract final class ModelsTexts {
  static String get title => tr('Modelle', 'Models');
  static String get analysisTitle => tr('Analyse', 'Analysis');
  static String get graphicsCardTitle => tr('Grafikkarte', 'Graphics card');
  static String get useGraphicsCard =>
      tr('NVIDIA-Grafikkarte nutzen (CUDA)', 'Use the NVIDIA card (CUDA)');
  static String get graphicsCardHint => tr(
    'Demucs rechnet auf der Karte. Ohne nutzbare Karte rechnet der Prozessor.',
    'Demucs runs on the card. Without a usable card the processor does it.',
  );
  static String get graphicsCardMissing => tr(
    'Dafür zuerst die NVIDIA-Bibliotheken herunterladen.',
    'Download the NVIDIA libraries first.',
  );
  static String get graphicsCardLibrariesName =>
      tr('NVIDIA-Bibliotheken', 'NVIDIA libraries');
  static String get graphicsCardDeleteMessage => tr(
    'Demucs rechnet danach auf dem Prozessor.',
    'Demucs then runs on the processor.',
  );
  static String get intro => tr(
    'Zum Aufteilen braucht der Server ein Modell. Modelle gehören nicht zu '
        'Veltrunox und werden von ihrer Quelle geladen.',
    'The server needs a model to split. Models are not part of Veltrunox and '
        'are downloaded from their source.',
  );
  static String get loading =>
      tr('Modelle werden geladen …', 'Loading models …');
  static String get failure => tr(
    'Die Modelle ließen sich nicht lesen.',
    'The models could not be read.',
  );
  static String get retry => tr('Erneut versuchen', 'Try again');
  static String get download => tr('Herunterladen', 'Download');
  static String get cancel => tr('Abbrechen', 'Cancel');
  static String get delete => tr('Löschen', 'Delete');
  static String get notInstalled => tr('Nicht installiert', 'Not installed');
  static String get installed => tr('Installiert', 'Installed');

  /// Megabytes of 1 000 000 bytes with one decimal.
  static String size(int bytes) {
    final number = (bytes / 1e6).toStringAsFixed(1);
    return '${tr(number.replaceAll('.', ','), number)} MB';
  }

  static String downloading(int received, int total) => tr(
    'Wird geladen: ${size(received)} von ${size(total)}',
    'Downloading: ${size(received)} of ${size(total)}',
  );

  static String source(String url) => tr('Quelle: $url', 'Source: $url');

  /// A code this version does not know is shown as it is.
  static String terms(String code) => switch (code) {
    'research_only' => tr(
      'Bedingungen: laut Autor nur für wissenschaftliche Zwecke.',
      'Terms: for scientific purposes only, as the author states.',
    ),
    'not_stated' => tr(
      'Bedingungen: Die Quelle nennt keine.',
      'Terms: the source states none.',
    ),
    'unknown' => tr(
      'Bedingungen: unbekannt; die Quelle ist eine Kopie eines nicht mehr '
          'vorhandenen Originals.',
      'Terms: unknown; the source is a copy of an original that is gone.',
    ),
    'mit' => tr('Bedingungen: MIT-Lizenz.', 'Terms: MIT License.'),
    'apache_2' => tr(
      'Bedingungen: Apache-Lizenz 2.0.',
      'Terms: Apache License 2.0.',
    ),
    'cc_by_nc_sa' => tr(
      'Bedingungen: CC BY-NC-SA 4.0, keine kommerzielle Nutzung.',
      'Terms: CC BY-NC-SA 4.0, no commercial use.',
    ),
    'nvidia' => tr(
      'Bedingungen: NVIDIAs eigene Lizenz für seine Bibliotheken; ONNX '
          'Runtime: MIT.',
      'Terms: NVIDIA’s own licence for its libraries; ONNX Runtime: MIT.',
    ),
    _ => tr('Bedingungen: $code', 'Terms: $code'),
  };

  static String downloadTitle(String model) =>
      tr('„$model“ herunterladen?', 'Download "$model"?');
  static String downloadMessage(int bytes, String url, String terms) => tr(
    '${size(bytes)}\n${source(url)}\n${ModelsTexts.terms(terms)}\n\n'
        'Die Bedingungen einzuhalten ist Sache des Betreibers.',
    '${size(bytes)}\n${source(url)}\n${ModelsTexts.terms(terms)}\n\n'
        'Observing the terms is the operator’s matter.',
  );
  static String deleteTitle(String model) =>
      tr('„$model“ löschen?', 'Delete "$model"?');
  static String get deleteMessage => tr(
    'Damit aufgeteilte Spuren bleiben. Zum erneuten Aufteilen muss das '
        'Modell wieder geladen werden.',
    'Stems split with it stay. To split with it again, it has to be '
        'downloaded again.',
  );
}
