import 'analysis_info.dart';

/// A recording as listed in the library.
class RecordingSummary {
  const RecordingSummary({
    required this.id,
    required this.title,
    this.lengthMs,
    this.analysis = const AnalysisInfo(),
    this.hasStems = false,
    this.split = const AnalysisInfo(),
    this.regions = const AnalysisInfo(),
    this.markerCount = 0,
  });

  final int id;
  final String title;

  /// Length of the audio; `null` until the server has scanned the recording.
  final int? lengthMs;
  final AnalysisInfo analysis;

  /// Whether it has been split into stems.
  final bool hasStems;

  /// Where splitting it into stems stands; it carries no values and is never
  /// [AnalysisStatus.done].
  final AnalysisInfo split;

  /// Where finding regions in its stems stands, as [split].
  final AnalysisInfo regions;

  /// How many labels and regions it has.
  final int markerCount;

  /// Whether a job for its stems waits, runs or has failed.
  bool get stemJobShown =>
      split.status != AnalysisStatus.none ||
      regions.status != AnalysisStatus.none;
}
