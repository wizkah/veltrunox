import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/frame_decoration.dart';
import '../../shared_ui/state_notice.dart';
import '../access/access_controller.dart';
import 'library_controller.dart';
import 'library_failure.dart';
import 'library_query.dart';
import 'library_query_controller.dart';
import 'library_selection.dart';
import 'library_texts.dart';
import 'library_toolbar.dart';
import 'upload_bar.dart';
import 'recording_details.dart';
import 'recording_flows.dart';
import 'recording_list.dart';
import 'recording_summary.dart';
import 'selection_keys.dart';

/// The library: a large song list with search and order. On a wide
/// screen the details of a recording stand beside the list; on a narrow one
/// they replace it. Opening or playing a recording is left to the caller.
class LibraryScreen extends ConsumerWidget {
  const LibraryScreen({
    required this.loadedId,
    required this.onOpenInPlayer,
    required this.onOpenInStems,
    required this.onPlay,
    this.previewBuilder,
    this.exchange,
    this.selectionActions,
    super.key,
  });

  /// The recording the player has loaded.
  final int? loadedId;
  final ValueChanged<int> onOpenInPlayer;
  final ValueChanged<int> onOpenInStems;
  final ValueChanged<int> onPlay;

  /// Builds the picture of a recording shown above its details.
  final Widget Function(RecordingSummary recording)? previewBuilder;

  /// What the caller offers beside the upload, for example the exchange menu.
  final Widget? exchange;

  /// What can be done with several chosen recordings, given in list order. It
  /// takes the place of the details on a wide screen and stands above the list
  /// on a narrow one.
  final Widget Function(List<int> ids)? selectionActions;

  /// From this width the details stand beside the list.
  static const _detailsBesideMin = AppBreakpoint.desktopMin;
  static const _detailsWidth = 400.0;

  /// From this width the import button in the title row shows its words.
  static const _titleRowWideMin = 560.0;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final library = ref.watch(libraryProvider);
    return library.when(
      data: (recordings) => _loaded(context, ref, recordings),
      loading: () => const _Loading(),
      error: (_, _) => LibraryFailure(
        onRetry: () => ref.read(libraryProvider.notifier).reload(),
      ),
    );
  }

  Widget _loaded(
    BuildContext context,
    WidgetRef ref,
    List<RecordingSummary> recordings,
  ) {
    final query = ref.watch(libraryQueryProvider);
    final listed = applyQuery(recordings, query);
    final listedIds = [for (final recording in listed) recording.id];
    final chosen = ref.watch(librarySelectionProvider).among(listedIds);
    final several = selectionActions != null && chosen.length > 1;
    final detailId = ref.watch(libraryDetailProvider);
    final detailed = recordings.where((recording) => recording.id == detailId);
    final details = detailed.isEmpty ? null : detailed.first;
    return LayoutBuilder(
      builder: (context, constraints) {
        final beside = constraints.maxWidth >= _detailsBesideMin;
        if (!beside && details != null) {
          return _details(context, ref, details, withBack: true);
        }
        final list = _list(
          context,
          ref,
          listed,
          query,
          chosen: chosen,
          detailId: detailId,
          beside: beside,
          actionsAbove: several && !beside,
        );
        if (!beside) return list;
        return Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Expanded(child: list),
            SizedBox(
              width: _detailsWidth,
              child: Padding(
                padding: const EdgeInsets.fromLTRB(
                  0,
                  AppSpace.s4,
                  AppSpace.s4,
                  AppSpace.s4,
                ),
                child: DecoratedBox(
                  decoration: frameDecoration(),
                  child: switch ((several, details)) {
                    (true, _) => selectionActions!(chosen),
                    (false, final details?) => _details(
                      context,
                      ref,
                      details,
                      withBack: false,
                    ),
                    _ => const _NoDetails(),
                  },
                ),
              ),
            ),
          ],
        );
      },
    );
  }

  static bool _manages(WidgetRef ref) =>
      ref.watch(rightsProvider)?.canManageRecordings ?? false;

  Widget _list(
    BuildContext context,
    WidgetRef ref,
    List<RecordingSummary> listed,
    LibraryQuery query, {
    required List<int> chosen,
    required int? detailId,
    required bool beside,
    required bool actionsAbove,
  }) {
    final queryController = ref.read(libraryQueryProvider.notifier);
    final selection = ref.read(librarySelectionProvider.notifier);
    final listedIds = [for (final recording in listed) recording.id];
    final uploads = ref.watch(rightsProvider)?.canUpload ?? false;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(
            AppSpace.s4,
            AppSpace.s4,
            AppSpace.s4,
            AppSpace.s2,
          ),
          // Importing and the exchange stand at the end of the title row, so
          // that they take no row of their own; a narrow list keeps the
          // import button's words in its tooltip.
          child: LayoutBuilder(
            builder: (context, constraints) => Row(
              children: [
                Expanded(
                  child: Text(
                    LibraryTexts.title,
                    style: Theme.of(context).textTheme.headlineMedium,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                if (uploads)
                  UploadButton(
                    compact: constraints.maxWidth < _titleRowWideMin,
                  ),
                ?exchange,
              ],
            ),
          ),
        ),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: AppSpace.s4),
          child: LibraryToolbar(
            query: query,
            onSearch: queryController.search,
            onSort: queryController.sortBy,
          ),
        ),
        if (uploads)
          const Padding(
            padding: EdgeInsets.fromLTRB(
              AppSpace.s4,
              AppSpace.s2,
              AppSpace.s4,
              0,
            ),
            child: UploadStatus(),
          ),
        if (actionsAbove)
          Padding(
            padding: const EdgeInsets.fromLTRB(
              AppSpace.s4,
              AppSpace.s3,
              AppSpace.s4,
              0,
            ),
            child: DecoratedBox(
              decoration: frameDecoration(),
              child: selectionActions!(chosen),
            ),
          ),
        const SizedBox(height: AppSpace.s2),
        Expanded(
          child: SelectionKeys(
            onAll: () => selection.all(listedIds),
            onClear: selection.clear,
            child: RecordingList(
              recordings: listed,
              isMarked: chosen.isEmpty
                  ? (id) => id == detailId
                  : chosen.contains,
              loadedId: loadedId,
              narrowed: query.narrows,
              onTap: (id) => _tap(ref, id, listedIds, beside: beside),
              onPlay: onPlay,
              onFrameStart: selection.startFrame,
              onFrame: (from, to) => selection.frame(from, to, listedIds),
              onFrameEnd: selection.endFrame,
            ),
          ),
        ),
      ],
    );
  }

  /// A plain click chooses the recording and shows its details; with Ctrl,
  /// Cmd or Shift it changes the selection. On a wide screen the details
  /// follow a selection that comes down to one.
  void _tap(WidgetRef ref, int id, List<int> listed, {required bool beside}) {
    final click = heldSelectionClick();
    final selection = ref.read(librarySelectionProvider.notifier);
    final details = ref.read(libraryDetailProvider.notifier);
    selection.click(id, click, listed);
    final chosen = ref.read(librarySelectionProvider).among(listed);
    if (click == SelectionClick.only) {
      details.show(id);
    } else if (beside && chosen.length == 1) {
      details.show(chosen.single);
    }
  }

  Widget _details(
    BuildContext context,
    WidgetRef ref,
    RecordingSummary recording, {
    required bool withBack,
  }) => RecordingDetails(
    recording: recording,
    preview: previewBuilder?.call(recording),
    onOpenInPlayer: () => onOpenInPlayer(recording.id),
    onOpenInStems: () => onOpenInStems(recording.id),
    onPlay: () => onPlay(recording.id),
    onRename: _manages(ref)
        ? () => renameRecordingFlow(context, ref, recording)
        : null,
    onDelete: _manages(ref)
        ? () => deleteRecordingFlow(context, ref, recording)
        : null,
    onBack: withBack ? ref.read(libraryDetailProvider.notifier).close : null,
  );
}

/// Stands in the detail panel while no recording is chosen.
class _NoDetails extends StatelessWidget {
  const _NoDetails();

  @override
  Widget build(BuildContext context) => Center(
    child: Padding(
      padding: const EdgeInsets.all(AppSpace.s6),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          const Icon(
            Icons.library_music_outlined,
            size: AppSpace.s8 + AppSpace.s4,
            color: AppColors.accentSoft,
          ),
          const SizedBox(height: AppSpace.s3),
          Text(
            LibraryTexts.chooseForDetails,
            textAlign: TextAlign.center,
            style: Theme.of(context).textTheme.bodySmall,
          ),
        ],
      ),
    ),
  );
}

class _Loading extends StatelessWidget {
  const _Loading();

  @override
  Widget build(BuildContext context) =>
      StateNotice(message: LibraryTexts.loading, busy: true);
}
