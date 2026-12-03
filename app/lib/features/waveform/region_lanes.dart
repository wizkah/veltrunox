import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../design/tokens/app_typography.dart';
import '../../shared_ui/clock_format.dart';
import '../markers/marker.dart';
import 'region_handle.dart';
import 'region_item.dart';
import 'region_lane_layout.dart';
import 'snap_targets.dart';
import 'time_viewport.dart';
import 'waveform_geometry.dart';
import 'waveform_texts.dart';

/// What of a region is dragged: one of its ends, or the whole region.
enum RegionGrip { start, end, body }

/// The regions below the waveform, in lanes. A handle of the selected region
/// moves its start or end; dragging the body of any region moves the whole
/// region and keeps its length. While dragging only the drawn region changes;
/// the lane assignment stays as it was until the drag ends and the new times
/// arrive as [regions], when the lanes are laid out anew.
class RegionLanes extends StatefulWidget {
  const RegionLanes({
    required this.regions,
    required this.markers,
    required this.viewport,
    required this.selectedId,
    required this.activeRange,
    required this.markedIds,
    required this.maxLanes,
    required this.snapEnabled,
    required this.onPlay,
    required this.onSelect,
    required this.onContext,
    required this.onResized,
    required this.onDeselect,
    this.colorOf,
    super.key,
  });

  final List<RegionMarker> regions;

  /// All markers of the recording; the snap targets come from them.
  final List<Marker> markers;
  final TimeViewport viewport;
  final int? selectedId;

  /// The range being played; the region with these times is highlighted.
  final TimeSpan? activeRange;

  /// The regions ticked in the marker list.
  final Set<int> markedIds;

  /// How many lanes to show; `null` shows all of them.
  final int? maxLanes;
  final bool snapEnabled;
  final ValueChanged<RegionMarker> onPlay;
  final ValueChanged<RegionMarker> onSelect;
  final ValueChanged<RegionMarker> onContext;

  /// A handle or a moved region was let go: the region with its new start and
  /// end.
  final void Function(RegionMarker region, int startMs, int endMs) onResized;

  /// The colour of a region by its name; `null` keeps the lane's tone.
  final Color? Function(RegionMarker region)? colorOf;

  /// The user touched something other than the selected region or its handles.
  final VoidCallback onDeselect;

  @override
  State<RegionLanes> createState() => _RegionLanesState();
}

class _RegionLanesState extends State<RegionLanes> {
  LaneAssignment _assignment = LaneAssignment.empty;
  _RegionDrag? _drag;

  /// The markers [_assignment] was made from; zooming leaves them as they are,
  /// so the lanes are not laid out again then.
  List<Marker>? _laidOut;

  @override
  void initState() {
    super.initState();
    _layOut();
  }

  void _layOut() {
    if (identical(_laidOut, widget.markers)) return;
    _laidOut = widget.markers;
    _assignment = layoutRegionLanes(widget.regions);
  }

  @override
  void didUpdateWidget(RegionLanes old) {
    super.didUpdateWidget(old);
    if (_drag == null) _layOut();
  }

  void _startDrag(RegionMarker region, RegionGrip grip) {
    setState(() {
      _drag = _RegionDrag(
        region: region,
        grip: grip,
        targets: widget.snapEnabled
            ? SnapTargets.from(widget.markers, excludeId: region.id)
            : null,
      );
    });
  }

  void _updateDrag(double deltaPx) {
    final drag = _drag;
    if (drag == null) return;
    setState(() => _drag = drag.moved(deltaPx, widget.viewport));
  }

  void _endDrag() {
    final drag = _drag;
    if (drag == null) return;
    setState(() => _drag = null);
    final (start, end) = (drag.startMs, drag.endMs);
    if (start != drag.region.startMs || end != drag.region.endMs) {
      widget.onResized(drag.region, start, end);
    }
  }

  @override
  Widget build(BuildContext context) {
    final viewport = widget.viewport;
    final shown = _assignment.visibleLanes(
      widget.maxLanes ?? _assignment.laneCount,
      selectedId: widget.selectedId,
    );
    return TapRegion(
      onTapOutside: widget.selectedId == null
          ? null
          : (_) => widget.onDeselect(),
      child: SizedBox(
        width: viewport.widthPx,
        height: WaveformGeometry.lanesHeight(shown.length),
        child: Stack(
          clipBehavior: Clip.hardEdge,
          children: [
            Positioned.fill(
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: widget.onDeselect,
              ),
            ),
            for (var row = 0; row < shown.length; row++) _track(row),
            for (final region in widget.regions)
              if (_rowOf(region, shown) case final row?)
                ..._regionWidgets(region, row),
          ],
        ),
      ),
    );
  }

  /// The faint track of one lane row; it shows where the lanes run and takes
  /// no touches.
  Widget _track(int row) => Positioned(
    left: 0,
    right: 0,
    top: row * (WaveformGeometry.laneHeight + WaveformGeometry.laneGap),
    height: WaveformGeometry.laneHeight,
    child: IgnorePointer(
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: AppColors.canvas.withValues(alpha: 0.5),
          borderRadius: BorderRadius.circular(AppRadius.small),
        ),
      ),
    ),
  );

  int? _rowOf(RegionMarker region, List<int> shown) {
    final lane = _assignment.laneOf(region.id);
    final row = lane == null ? -1 : shown.indexOf(lane);
    return row < 0 ? null : row;
  }

  List<Widget> _regionWidgets(RegionMarker region, int row) {
    final viewport = widget.viewport;
    final drag = _drag;
    final shownRegion = drag != null && drag.region.id == region.id
        ? drag.preview
        : region;
    final left = viewport.timeToX(shownRegion.startMs.toDouble());
    final right = viewport.timeToX(shownRegion.endMs.toDouble());
    if (right < 0 || left > viewport.widthPx) return const [];
    final width = math.max(right - left, WaveformGeometry.regionMinWidth);
    final top = row * (WaveformGeometry.laneHeight + WaveformGeometry.laneGap);
    final selected = region.id == widget.selectedId;
    final dragged = drag != null && drag.region.id == region.id;
    return [
      Positioned(
        left: left,
        top: top,
        width: width,
        // A tap plays or selects; a horizontal drag moves the region.
        child: GestureDetector(
          onHorizontalDragStart: (_) => _startDrag(region, RegionGrip.body),
          onHorizontalDragUpdate: (details) => _updateDrag(details.delta.dx),
          onHorizontalDragEnd: (_) => _endDrag(),
          onHorizontalDragCancel: _endDrag,
          child: MouseRegion(
            cursor: dragged
                ? SystemMouseCursors.grabbing
                : SystemMouseCursors.basic,
            child: RegionItem(
              region: shownRegion,
              selected: selected,
              active: region.isActiveIn(widget.activeRange),
              marked: widget.markedIds.contains(region.id),
              toneIndex: _assignment.laneOf(region.id) ?? 0,
              color: widget.colorOf?.call(region),
              showSelectButton: width >= 72,
              onPlay: () {
                if (!selected) widget.onDeselect();
                widget.onPlay(region);
              },
              onSelect: () => widget.onSelect(region),
              onContext: () => widget.onContext(region),
            ),
          ),
        ),
      ),
      if (selected) ...[
        _handle(region, RegionGrip.start, left, top),
        _handle(region, RegionGrip.end, left + width, top),
      ],
      if (dragged)
        Positioned(
          left: (drag.grip == RegionGrip.end ? left + width : left) - 24,
          top: top,
          child: _TimeHint(
            ms: drag.grip == RegionGrip.end ? drag.endMs : drag.startMs,
          ),
        ),
    ];
  }

  Widget _handle(RegionMarker region, RegionGrip grip, double x, double top) =>
      Positioned(
        left: x - WaveformGeometry.handleHitWidth / 2,
        top: top,
        child: RegionHandle(
          label: grip == RegionGrip.start
              ? WaveformTexts.regionStart
              : WaveformTexts.regionEnd,
          onDragStart: () => _startDrag(region, grip),
          onDragUpdate: _updateDrag,
          onDragEnd: _endDrag,
        ),
      );
}

/// The state of one drag: how far the pointer has moved in time and the times
/// the region settles on. An end snaps to a marker if snapping is on; a moved
/// region snaps by its start or, failing that, by its end.
final class _RegionDrag {
  _RegionDrag({
    required this.region,
    required this.grip,
    required this.targets,
    this.deltaMs = 0,
    int? startMs,
    int? endMs,
  }) : startMs = startMs ?? region.startMs,
       endMs = endMs ?? region.endMs;

  final RegionMarker region;
  final RegionGrip grip;
  final SnapTargets? targets;
  final double deltaMs;
  final int startMs;
  final int endMs;

  RegionMarker get preview => RegionMarker(
    id: region.id,
    version: region.version,
    title: region.title,
    startMs: startMs,
    endMs: endMs,
  );

  _RegionDrag moved(double deltaPx, TimeViewport viewport) {
    final delta = deltaMs + deltaPx * viewport.msPerPx;
    final (start, end) = switch (grip) {
      RegionGrip.start => (_movedStart(delta, viewport), region.endMs),
      RegionGrip.end => (region.startMs, _movedEnd(delta, viewport)),
      RegionGrip.body => _shifted(delta, viewport),
    };
    return _RegionDrag(
      region: region,
      grip: grip,
      targets: targets,
      deltaMs: delta,
      startMs: start,
      endMs: end,
    );
  }

  int _snapped(double ms, TimeViewport viewport) =>
      targets?.nearest(ms, viewport) ?? ms.round();

  /// Kept one millisecond before the end.
  int _movedStart(double delta, TimeViewport viewport) {
    final raw = (region.startMs + delta).clamp(0.0, viewport.durationMs * 1.0);
    return math.max(0, math.min(_snapped(raw, viewport), region.endMs - 1));
  }

  /// Kept one millisecond after the start.
  int _movedEnd(double delta, TimeViewport viewport) {
    final raw = (region.endMs + delta).clamp(0.0, viewport.durationMs * 1.0);
    return math.max(_snapped(raw, viewport), region.startMs + 1);
  }

  /// The whole region, inside the recording and as long as before.
  (int, int) _shifted(double delta, TimeViewport viewport) {
    final length = region.endMs - region.startMs;
    final latest = math.max(0, viewport.durationMs - length);
    final raw = (region.startMs + delta).clamp(0.0, latest * 1.0);
    final byStart = targets?.nearest(raw, viewport);
    final byEnd = byStart == null
        ? targets?.nearest(raw + length, viewport)
        : null;
    final start = (byStart ?? (byEnd == null ? raw.round() : byEnd - length))
        .clamp(0, latest);
    return (start, start + length);
  }
}

class _TimeHint extends StatelessWidget {
  const _TimeHint({required this.ms});

  final int ms;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 4),
    color: AppColors.canvas,
    child: Text(
      formatClockExact(ms),
      style: const TextStyle(
        color: AppColors.textPrimary,
        fontSize: AppTypography.sizeSmall,
      ),
    ),
  );
}
