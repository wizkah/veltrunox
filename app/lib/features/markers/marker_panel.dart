import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/state_notice.dart';
import 'marker.dart';
import 'marker_controller.dart';
import 'marker_filter_bar.dart';
import 'marker_flows.dart';
import 'marker_list_footer.dart';
import 'marker_order.dart';
import 'marker_row.dart';
import 'marker_selection.dart';
import 'marker_texts.dart';

/// The markers of a recording as one chronological list with a filter, a play
/// button per row, and the forms to add a region and to change or delete a
/// marker. "Edit" (filled while on) lets markers be ticked; below the list one button adds a
/// region (or one over the ticked markers) and one deletes the ticked ones.
/// Playing is done by the caller ([onPlay]); the panel knows no player.
/// Given a bounded height, the list scrolls inside it and the rest stays in
/// place.
class MarkerPanel extends ConsumerWidget {
  const MarkerPanel({
    required this.recordingId,
    required this.lengthMs,
    required this.readPlayhead,
    required this.onPlay,
    this.exchange,
    this.activeRange,
    this.regionColorOf,
    super.key,
  });

  final int recordingId;

  /// The recording's length, if known.
  final int? lengthMs;

  /// The current playback position, for the start of a new region.
  final Future<int?> Function() readPlayhead;
  final ValueChanged<Marker> onPlay;

  /// What the caller offers beside "Edit", for example the exchange menu.
  final Widget? exchange;

  /// The range of the region being played, if any; that region is highlighted.
  final TimeSpan? activeRange;

  /// The colour of a region by its name; `null` keeps the plain one.
  final Color? Function(RegionMarker region)? regionColorOf;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final markers = ref.watch(markersProvider(recordingId));
    final filter = ref.watch(markerFilterProvider);
    MarkerFlows flows() => MarkerFlows(
      context: context,
      controller: ref.read(markerControllerProvider(recordingId)),
      lengthMs: lengthMs,
    );
    return LayoutBuilder(
      builder: (context, constraints) => _panel(
        context,
        ref,
        flows,
        markers,
        filter,
        scrolling: constraints.hasBoundedHeight,
      ),
    );
  }

  Widget _panel(
    BuildContext context,
    WidgetRef ref,
    MarkerFlows Function() flows,
    AsyncValue<List<Marker>> markers,
    MarkerFilter filter, {
    required bool scrolling,
  }) {
    final content = markers.when(
      data: (all) => _list(ref, all, filter, flows),
      loading: _loading,
      error: (_, _) =>
          _failure(() => ref.invalidate(markersProvider(recordingId))),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: scrolling ? MainAxisSize.max : MainAxisSize.min,
      children: [
        _header(context, ref),
        const SizedBox(height: AppSpace.s3),
        MarkerFilterBar(
          selected: filter,
          onSelected: ref.read(markerFilterProvider.notifier).select,
        ),
        const SizedBox(height: AppSpace.s2),
        if (scrolling)
          Expanded(child: SingleChildScrollView(child: content))
        else
          content,
        const SizedBox(height: AppSpace.s2),
        _footer(ref, markers.value ?? const [], flows),
      ],
    );
  }

  /// The title with "Edit" and what the caller offers beside it; a narrow
  /// panel moves them below the title.
  Widget _header(BuildContext context, WidgetRef ref) {
    final selecting = ref.watch(markerSelectingProvider(recordingId));
    return Wrap(
      spacing: AppSpace.s2,
      runSpacing: AppSpace.s2,
      alignment: WrapAlignment.spaceBetween,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        Text(MarkerTexts.title, style: Theme.of(context).textTheme.titleLarge),
        Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            // One label in both states, so that the header does not move;
            // while ticking, the button is filled.
            Semantics(
              toggled: selecting,
              child: ActionButton(
                label: MarkerTexts.edit,
                icon: Icons.checklist,
                kind: selecting ? ActionKind.primary : ActionKind.secondary,
                onPressed: ref
                    .read(markerSelectingProvider(recordingId).notifier)
                    .toggle,
              ),
            ),
            ?exchange,
          ],
        ),
      ],
    );
  }

  Widget _footer(
    WidgetRef ref,
    List<Marker> all,
    MarkerFlows Function() flows,
  ) {
    final selection = ref.read(markerSelectionProvider(recordingId).notifier);
    final chosen = selectedMarkers(
      all,
      ref.watch(markerSelectionProvider(recordingId)),
    );
    return MarkerListFooter(
      selectedCount: chosen.length,
      onAdd: () async =>
          flows().addRegion(playheadMs: await readPlayhead() ?? 0),
      onAddFromSelection: () async {
        if (await flows().addCovering(chosen)) selection.clear();
      },
      onDeleteSelection: () async {
        if (await flows().deleteAll(chosen)) selection.clear();
      },
    );
  }

  Widget _list(
    WidgetRef ref,
    List<Marker> all,
    MarkerFilter filter,
    MarkerFlows Function() flows,
  ) {
    final shown = orderMarkers(all, filter);
    if (shown.isEmpty) {
      return StateNotice(
        message: all.isEmpty ? MarkerTexts.empty : MarkerTexts.emptyFiltered,
        icon: Icons.bookmark_border,
        framed: false,
      );
    }
    final ticked = ref.watch(markerSelectionProvider(recordingId));
    final selecting = ref.watch(markerSelectingProvider(recordingId));
    return Column(
      children: [
        for (final marker in shown)
          MarkerRow(
            key: ValueKey('${marker.runtimeType}-${marker.id}'),
            marker: marker,
            active: marker is RegionMarker && marker.isActiveIn(activeRange),
            color: marker is RegionMarker ? regionColorOf?.call(marker) : null,
            selected: selecting ? ticked.contains(markerKeyOf(marker)) : null,
            onToggleSelected: () => ref
                .read(markerSelectionProvider(recordingId).notifier)
                .toggle(markerKeyOf(marker)),
            onPlay: () => onPlay(marker),
            onEdit: () => flows().edit(marker),
            onDelete: () => flows().delete(marker),
            onDuplicate: () {
              if (marker is RegionMarker) flows().duplicate(marker);
            },
            onSplit: () async {
              if (marker is! RegionMarker) return;
              final position = await readPlayhead();
              if (position != null) await flows().split(marker, position);
            },
          ),
      ],
    );
  }

  Widget _loading() => const Padding(
    padding: EdgeInsets.all(AppSpace.s4),
    child: Center(child: CircularProgressIndicator()),
  );

  Widget _failure(VoidCallback onRetry) => StateNotice(
    message: MarkerTexts.failure,
    icon: Icons.error_outline,
    tone: NoticeTone.error,
    actionLabel: MarkerTexts.retry,
    actionIcon: Icons.refresh,
    onAction: onRetry,
    framed: false,
  );
}
