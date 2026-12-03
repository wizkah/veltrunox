import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/app_icon_button.dart';
import '../../shared_ui/clock_format.dart';
import 'marker.dart';
import 'marker_actions_sheet.dart';
import 'marker_texts.dart';

/// One marker in the list: type icon, name, time, a direct play button and a
/// menu with the other actions. While markers are ticked, the row shows a
/// tick box instead of the play button and a tap ticks it, so that name and
/// time keep two lines also in a narrow panel; a tap plays otherwise.
class MarkerRow extends StatelessWidget {
  const MarkerRow({
    required this.marker,
    required this.onPlay,
    required this.onEdit,
    required this.onDelete,
    required this.onDuplicate,
    required this.onSplit,
    this.active = false,
    this.color,
    this.selected,
    this.onToggleSelected,
    super.key,
  });

  final Marker marker;
  final VoidCallback onPlay;
  final VoidCallback onEdit;
  final VoidCallback onDelete;

  /// Offered for regions only.
  final VoidCallback onDuplicate;
  final VoidCallback onSplit;

  /// The region is the one being played.
  final bool active;

  /// The colour of a region by its name, for its icon.
  final Color? color;

  /// Whether the row is ticked; `null` for a marker that cannot be ticked.
  final bool? selected;
  final VoidCallback? onToggleSelected;

  bool get _ticking => selected != null;

  @override
  Widget build(BuildContext context) => ListTile(
    horizontalTitleGap: AppSpace.s3,
    minLeadingWidth: 0,
    tileColor: active ? AppColors.action.withValues(alpha: 0.18) : null,
    // Every row reserves the bar, so the active one is not shifted by it.
    shape: Border(
      left: BorderSide(
        color: active ? AppColors.action : Colors.transparent,
        width: 4,
      ),
    ),
    leading: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (selected != null)
          Semantics(
            label: MarkerTexts.select(marker.title),
            child: Checkbox(
              value: selected,
              visualDensity: VisualDensity.compact,
              // The whole row ticks it too, so the box needs no target of its own.
              materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
              onChanged: (_) => onToggleSelected?.call(),
            ),
          ),
        Icon(
          active
              ? Icons.graphic_eq
              : switch (marker) {
                  LabelMarker() => Icons.place_outlined,
                  RegionMarker() => Icons.linear_scale,
                },
          semanticLabel: active ? MarkerTexts.activeRegion : null,
          color: active ? AppColors.action : color ?? AppColors.accentSoft,
        ),
      ],
    ),
    title: Text(marker.title, maxLines: 1, overflow: TextOverflow.ellipsis),
    subtitle: Text(_time, maxLines: 1, overflow: TextOverflow.ellipsis),
    onTap: _ticking ? onToggleSelected : onPlay,
    trailing: Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (!_ticking)
          AppIconButton(
            tooltip: MarkerTexts.play(marker.title),
            icon: Icons.play_arrow,
            onPressed: onPlay,
          ),
        PopupMenuButton<MarkerAction>(
          tooltip: MarkerTexts.moreFor(marker.title),
          onSelected: (action) => switch (action) {
            MarkerAction.edit => onEdit(),
            MarkerAction.duplicate => onDuplicate(),
            MarkerAction.split => onSplit(),
            MarkerAction.delete => onDelete(),
          },
          itemBuilder: (_) => [
            for (final action in MarkerAction.of(marker))
              PopupMenuItem(value: action, child: Text(action.label)),
          ],
        ),
      ],
    ),
  );

  String get _time => switch (marker) {
    final LabelMarker label => MarkerTexts.label(formatClock(label.positionMs)),
    final RegionMarker region => MarkerTexts.region(
      formatClock(region.startMs),
      formatClock(region.endMs),
    ),
  };
}
