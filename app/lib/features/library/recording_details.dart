import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/clock_format.dart';
import 'analysis_info.dart';
import 'analysis_summary.dart';
import 'library_texts.dart';
import 'recording_summary.dart';
import 'split_summary.dart';
import 'stems_badge.dart';

/// What the library knows about one recording, and what can be done with it:
/// open it in the player (the main action) or on the stems page, or play it at once. On a narrow screen it is a view of its own, with a way [onBack].
class RecordingDetails extends StatelessWidget {
  const RecordingDetails({
    required this.recording,
    required this.onOpenInPlayer,
    required this.onOpenInStems,
    required this.onPlay,
    this.preview,
    this.onRename,
    this.onDelete,
    this.onBack,
    super.key,
  });

  final RecordingSummary recording;

  /// A picture of the recording above its title (its waveform); the library
  /// does not know how it is made.
  final Widget? preview;
  final VoidCallback onOpenInPlayer;

  /// Offered with and without stems, as that is where a recording is split.
  final VoidCallback onOpenInStems;
  final VoidCallback onPlay;

  /// Only for those who may manage recordings; without them the actions are not shown.
  final VoidCallback? onRename;
  final VoidCallback? onDelete;

  /// Leads back to the list; only for the view of its own.
  final VoidCallback? onBack;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context).textTheme;
    final analysis = recording.analysis;
    return SingleChildScrollView(
      padding: const EdgeInsets.all(AppSpace.s4),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (onBack != null)
            TextButton.icon(
              onPressed: onBack,
              icon: const Icon(Icons.arrow_back),
              label: Text(LibraryTexts.back),
            ),
          if (preview != null) ...[
            preview!,
            const SizedBox(height: AppSpace.s4),
          ],
          Text(recording.title, style: theme.headlineMedium),
          const SizedBox(height: AppSpace.s3),
          AnalysisSummary(analysis: analysis),
          const SizedBox(height: AppSpace.s3),
          if (recording.split.status != AnalysisStatus.none) ...[
            SplitSummary(split: recording.split),
            const SizedBox(height: AppSpace.s3),
          ],
          if (recording.hasStems) ...[
            const StemsBadge(),
            const SizedBox(height: AppSpace.s3),
          ],
          if (recording.lengthMs != null)
            _Value(LibraryTexts.lengthLabel, formatClock(recording.lengthMs!)),
          ..._values(analysis.values),
          const SizedBox(height: AppSpace.s4),
          SizedBox(
            width: double.infinity,
            child: ActionButton(
              label: LibraryTexts.openInPlayer,
              icon: Icons.open_in_new,
              onPressed: onOpenInPlayer,
            ),
          ),
          const SizedBox(height: AppSpace.s3),
          SizedBox(
            width: double.infinity,
            child: ActionButton(
              label: LibraryTexts.openInStems,
              icon: Icons.call_split,
              kind: ActionKind.secondary,
              onPressed: onOpenInStems,
            ),
          ),
          const SizedBox(height: AppSpace.s3),
          Wrap(
            spacing: AppSpace.s3,
            runSpacing: AppSpace.s3,
            children: [
              ActionButton(
                label: LibraryTexts.play,
                icon: Icons.play_arrow,
                kind: ActionKind.secondary,
                onPressed: onPlay,
              ),
              if (onRename != null)
                ActionButton(
                  label: LibraryTexts.rename,
                  icon: Icons.edit_outlined,
                  kind: ActionKind.secondary,
                  onPressed: onRename,
                ),
              if (onDelete != null)
                ActionButton(
                  label: LibraryTexts.delete,
                  icon: Icons.delete_outline,
                  kind: ActionKind.danger,
                  onPressed: onDelete,
                ),
            ],
          ),
        ],
      ),
    );
  }

  /// The chips above show analysed values; only their absence is said here.
  List<Widget> _values(AnalysisValues? values) =>
      values == null ? [Text(LibraryTexts.notAnalysed)] : const [];
}

class _Value extends StatelessWidget {
  const _Value(this.label, this.value);

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: AppSpace.s1),
    child: Text.rich(
      TextSpan(
        children: [
          TextSpan(
            text: '$label: ',
            style: Theme.of(context).textTheme.bodySmall,
          ),
          TextSpan(text: value),
        ],
      ),
    ),
  );
}
