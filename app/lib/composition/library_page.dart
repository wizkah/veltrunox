import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../app_shell/shell_destination.dart';
import '../features/library/library_screen.dart';
import '../features/player/player_controller.dart';
import 'batch_split.dart';
import 'bookmark_exchange.dart';
import 'recording_preview.dart';

/// The library with its recordings wired to the shared player: opening one
/// loads it and leads to the player or the stems page; playing one loads and
/// plays it while the library stays.
class LibraryPage extends ConsumerWidget {
  const LibraryPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final loadedId = ref.watch(
      playerStateProvider.select((state) => state.value?.recordingId),
    );
    final player = ref.read(playerControllerProvider);
    final shell = ref.read(shellDestinationProvider.notifier);
    // Opening loads the recording for everybody and shows its page.
    void open(int id, ShellDestination destination) {
      if (id != loadedId) player.select(id);
      shell.select(destination);
    }

    return LibraryScreen(
      loadedId: loadedId,
      exchange: const BookmarkExchangeMenu(),
      selectionActions: (ids) => BatchSplit(recordingIds: ids),
      previewBuilder: (recording) => recording.lengthMs == null
          ? const SizedBox.shrink()
          : RecordingPreview(
              recordingId: recording.id,
              lengthMs: recording.lengthMs!,
            ),
      onOpenInPlayer: (id) => open(id, ShellDestination.player),
      onOpenInStems: (id) => open(id, ShellDestination.stems),
      onPlay: (id) {
        if (id == loadedId) {
          player.play();
        } else {
          player.selectAndPlay(id);
        }
      },
    );
  }
}
