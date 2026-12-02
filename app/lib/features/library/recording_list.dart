import 'package:material_ui/material_ui.dart';

import '../../shared_ui/state_notice.dart';
import 'library_texts.dart';
import 'recording_summary.dart';
import 'recording_tile.dart';
import 'selection_frame.dart';

/// The recordings as a large list. An empty list says why it is empty. With a
/// mouse a frame can be dragged over the rows to choose them.
class RecordingList extends StatelessWidget {
  const RecordingList({
    required this.recordings,
    required this.isMarked,
    required this.loadedId,
    required this.narrowed,
    required this.onTap,
    required this.onPlay,
    required this.onFrameStart,
    required this.onFrame,
    required this.onFrameEnd,
    super.key,
  });

  final List<RecordingSummary> recordings;

  /// Whether the recording is chosen or its details are shown.
  final bool Function(int id) isMarked;
  final int? loadedId;

  /// A search or filter is active, so an empty list is no empty library.
  final bool narrowed;
  final ValueChanged<int> onTap;
  final ValueChanged<int> onPlay;

  /// A frame is dragged: it begins, spans the recordings [from] to [to] by
  /// id, and ends.
  final void Function({required bool adding}) onFrameStart;
  final void Function(int from, int to) onFrame;
  final VoidCallback onFrameEnd;

  @override
  Widget build(BuildContext context) {
    if (recordings.isEmpty) {
      // It scrolls where little height is left for the list.
      return Center(
        child: SingleChildScrollView(
          child: StateNotice(
            message: narrowed ? LibraryTexts.noMatch : LibraryTexts.empty,
            icon: narrowed ? Icons.search_off : Icons.library_music_outlined,
          ),
        ),
      );
    }
    return SelectionFrame(
      onStart: onFrameStart,
      onSpan: (from, to) => onFrame(recordings[from].id, recordings[to].id),
      onEnd: onFrameEnd,
      builder: (context, controller) => ListView.builder(
        controller: controller,
        itemCount: recordings.length,
        itemBuilder: (context, index) {
          final recording = recordings[index];
          return SelectionFrame.row(
            index,
            RecordingTile(
              recording: recording,
              selected: isMarked(recording.id),
              loaded: recording.id == loadedId,
              onTap: () => onTap(recording.id),
              onPlay: () => onPlay(recording.id),
            ),
          );
        },
      ),
    );
  }
}
