import 'package:material_ui/material_ui.dart';

import '../../shared_ui/activity_status.dart';
import 'analysis_info.dart';
import 'analysis_progress.dart';
import 'library_texts.dart';
import 'recording_summary.dart';

/// Where a job for the stems of a recording stands while it waits, runs or
/// has failed: splitting it first, else finding its regions; nothing
/// otherwise.
class SplitSummary extends StatelessWidget {
  const SplitSummary({required this.recording, super.key});

  final RecordingSummary recording;

  @override
  Widget build(BuildContext context) {
    final split = recording.split;
    if (split.status != AnalysisStatus.none) {
      return _shown(
        split,
        icon: Icons.call_split,
        queued: LibraryTexts.splitQueued,
        running: LibraryTexts.splitRunning,
        failed: LibraryTexts.splitFailed,
      );
    }
    return _shown(
      recording.regions,
      icon: Icons.auto_awesome,
      queued: LibraryTexts.regionsQueued,
      running: LibraryTexts.regionsRunning,
      failed: LibraryTexts.regionsFailed,
    );
  }

  Widget _shown(
    AnalysisInfo job, {
    required IconData icon,
    required String queued,
    required String Function(int percent) running,
    required String Function(String? code) failed,
  }) => switch (job.status) {
    AnalysisStatus.queued => AnalysisProgress(label: queued, icon: icon),
    AnalysisStatus.running => AnalysisProgress(
      label: running(job.percent),
      share: job.percent / 100,
      icon: icon,
    ),
    AnalysisStatus.failed => ActivityStatus(
      state: ActivityState.error,
      label: failed(job.failure),
    ),
    _ => const SizedBox.shrink(),
  };
}
