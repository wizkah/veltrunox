import 'package:flutter/gestures.dart' show kDoubleTapTimeout;
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/app_icon_button.dart';
import 'analysis_format.dart';
import 'analysis_summary.dart';
import 'library_texts.dart';
import 'marker_count_badge.dart';
import 'recording_summary.dart';
import 'split_summary.dart';
import 'stems_badge.dart';

/// One recording in the list, as a card: a direct play button, its title, how
/// many markers it has and the state or values of its analysis and where
/// splitting it stands. Tapping the card asks for its details or chooses it; a
/// second tap in quick succession (a double click) plays it as well. A chosen
/// card, or the one whose details are shown, is outlined in orange.
class RecordingTile extends StatefulWidget {
  const RecordingTile({
    required this.recording,
    required this.selected,
    required this.loaded,
    required this.onTap,
    required this.onPlay,
    super.key,
  });

  final RecordingSummary recording;

  /// It is chosen, or its details are shown.
  final bool selected;

  /// The player has it loaded.
  final bool loaded;
  final VoidCallback onTap;
  final VoidCallback onPlay;

  @override
  State<RecordingTile> createState() => _RecordingTileState();
}

class _RecordingTileState extends State<RecordingTile> {
  static final _restBorder = AppColors.border.withValues(alpha: 0.6);

  /// When the card was last tapped; a tap soon after it is a double tap.
  /// Counted here rather than by a gesture detector, so that a single tap is
  /// not held back until a second one can no longer come.
  DateTime? _lastTap;

  RecordingSummary get recording => widget.recording;

  void _tap() {
    widget.onTap();
    final now = DateTime.now();
    final last = _lastTap;
    if (last != null && now.difference(last) <= kDoubleTapTimeout) {
      _lastTap = null;
      widget.onPlay();
    } else {
      _lastTap = now;
    }
  }

  Widget? _subtitle() {
    final analysed = analysisLine(recording.analysis).isNotEmpty;
    final splitting = recording.stemJobShown;
    final marked = recording.markerCount > 0;
    if (!analysed && !recording.hasStems && !splitting && !marked) return null;
    return Padding(
      padding: const EdgeInsets.only(top: AppSpace.s1),
      child: Wrap(
        spacing: AppSpace.s3,
        runSpacing: AppSpace.s1,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          if (analysed) AnalysisSummary(analysis: recording.analysis),
          if (recording.hasStems) const StemsBadge(),
          if (marked) MarkerCountBadge(count: recording.markerCount),
          if (splitting) SplitSummary(recording: recording),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final selected = widget.selected;
    final radius = BorderRadius.circular(AppRadius.medium);
    return Padding(
      padding: const EdgeInsets.symmetric(
        horizontal: AppSpace.s4,
        vertical: AppSpace.s1,
      ),
      child: AnimatedContainer(
        duration: AppMotion.quick,
        decoration: BoxDecoration(
          color: selected
              ? Color.alphaBlend(
                  AppColors.action.withValues(alpha: 0.08),
                  AppColors.surface,
                )
              : AppColors.surface.withValues(alpha: 0.5),
          border: Border.all(
            color: selected ? AppColors.action : _restBorder,
            width: AppSize.borderWidth,
          ),
          borderRadius: radius,
          boxShadow: selected
              ? [
                  BoxShadow(
                    color: AppColors.action.withValues(alpha: 0.25),
                    blurRadius: AppSpace.s3,
                  ),
                ]
              : null,
        ),
        // Its own transparent material, so the ink of a tap shows on the card.
        child: Material(
          type: MaterialType.transparency,
          child: ListTile(
            shape: RoundedRectangleBorder(borderRadius: radius),
            selectedColor: AppColors.textPrimary,
            selectedTileColor: Colors.transparent,
            leading: AppIconButton(
              tooltip: LibraryTexts.playRecording(recording.title),
              icon: Icons.play_arrow,
              framed: true,
              onPressed: widget.onPlay,
            ),
            title: Text(recording.title),
            subtitle: _subtitle(),
            trailing: widget.loaded
                ? Icon(
                    Icons.graphic_eq,
                    color: AppColors.accentSoft,
                    semanticLabel: LibraryTexts.loaded,
                  )
                : null,
            selected: selected,
            onTap: _tap,
          ),
        ),
      ),
    );
  }
}
