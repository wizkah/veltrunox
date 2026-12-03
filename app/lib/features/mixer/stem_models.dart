/// One stem of a recording.
class Stem {
  const Stem({required this.name, required this.key});

  final String name;

  /// Changes with the content, so a new stem gets a new waveform.
  final String key;

  @override
  bool operator ==(Object other) =>
      other is Stem && other.name == name && other.key == key;

  @override
  int get hashCode => Object.hash(name, key);
}

/// The stems of a recording and what can become of them.
class StemOverview {
  const StemOverview({
    this.stems = const [],
    this.analysisAvailable = false,
    this.analysingPercent,
    this.creatingRegions = false,
    this.failureCode,
    this.sets = const [],
    this.selectedSet,
    this.splitModels = const {},
    this.regionsAvailable = false,
    this.findsStructure = false,
  });

  /// The names of the models the recording can be split with now.
  final Set<String> splitModels;

  /// Whether regions can be created from these stems.
  final bool regionsAvailable;

  /// Whether the server can find the structure of a recording in its stems
  /// at all, so also once a split has made them.
  final bool findsStructure;

  /// The stems of the selected set.
  final List<Stem> stems;

  /// The sets the recording has, by the name of their model ([SplitModel] or
  /// `imported`), and the one whose [stems] these are.
  final List<String> sets;
  final String? selectedSet;

  /// Whether the server can analyse recordings.
  final bool analysisAvailable;

  /// Percent done while a job waits or runs; `null` without one.
  final int? analysingPercent;

  /// Whether that job creates regions rather than stems.
  final bool creatingRegions;

  /// Why the last job failed.
  final String? failureCode;
}

/// What an imported stem package gave.
class ImportedStems {
  const ImportedStems({
    required this.title,
    required this.stems,
    required this.regionsAdded,
  });

  final String title;
  final int stems;
  final int regionsAdded;
}

/// The models a recording can be split with; the name is the one of the server.
enum SplitModel { demucs4, demucs6, bs4, sw6, mel4, vocals }
