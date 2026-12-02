import 'package:material_ui/material_ui.dart';

import '../../shared_ui/activity_status.dart';
import 'analysis_info.dart';
import 'analysis_progress.dart';
import 'library_texts.dart';

/// Where splitting a recording into stems stands while it waits, runs or has
/// failed; nothing otherwise.
class SplitSummary extends StatelessWidget {
  const SplitSummary({required this.split, super.key});

  final AnalysisInfo split;

  @override
  Widget build(BuildContext context) => switch (split.status) {
    AnalysisStatus.queued => AnalysisProgress(
      label: LibraryTexts.splitQueued,
      icon: Icons.call_split,
    ),
    AnalysisStatus.running => AnalysisProgress(
      label: LibraryTexts.splitRunning(split.percent),
      share: split.percent / 100,
      icon: Icons.call_split,
    ),
    AnalysisStatus.failed => ActivityStatus(
      state: ActivityState.error,
      label: LibraryTexts.splitFailed(split.failure),
    ),
    _ => const SizedBox.shrink(),
  };
}
