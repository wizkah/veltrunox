import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/clock_format.dart';
import '../library/analysis_format.dart';
import 'player_analysis.dart';
import 'player_texts.dart';

/// The loaded recording in the transport bar: its title and, below, the key and
/// tempo that sound now and the length. Values that differ from the analysed
/// ones carry a mark and colour; unknown ones are left out. A tap calls
/// [onOpen].
class NowPlayingLabel extends StatelessWidget {
  const NowPlayingLabel({
    required this.title,
    required this.onOpen,
    this.analysis,
    this.lengthMs,
    this.speed = 1,
    this.keyShiftSemitones = 0,
    super.key,
  });

  final String title;
  final VoidCallback onOpen;
  final PlayerAnalysis? analysis;
  final int? lengthMs;
  final double speed;
  final int keyShiftSemitones;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context).textTheme;
    final details = _details();
    return InkWell(
      borderRadius: BorderRadius.circular(AppRadius.small),
      onTap: onOpen,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            title,
            style: theme.titleMedium,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
          if (details.isNotEmpty)
            Text.rich(
              TextSpan(
                children: [
                  for (final (index, detail) in details.indexed) ...[
                    if (index > 0) const TextSpan(text: ' · '),
                    TextSpan(
                      text: detail.changed ? '${detail.text}*' : detail.text,
                      semanticsLabel: detail.changed
                          ? PlayerTexts.changedValue(detail.text)
                          : null,
                      style: detail.changed
                          ? const TextStyle(color: AppColors.action)
                          : null,
                    ),
                  ],
                ],
              ),
              style: theme.bodySmall,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
        ],
      ),
    );
  }

  /// "F-Dur*", "90,0 bpm*", "3:14".
  List<({String text, bool changed})> _details() {
    final found = analysis;
    final tonic = found?.keyTonic;
    final length = lengthMs;
    return [
      if (tonic != null)
        (
          text: keyName(tonic + keyShiftSemitones, minor: found!.keyMinor),
          changed: keyShiftSemitones % 12 != 0,
        ),
      if (found != null)
        (
          text: PlayerTexts.tempoValue(found.tempoBpm * speed),
          changed: (speed - 1).abs() >= 0.005,
        ),
      if (length != null) (text: formatClock(length), changed: false),
    ];
  }
}
