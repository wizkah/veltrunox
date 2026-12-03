import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';

/// Lets a mouse drag a frame over the rows of a scrolling list; the rows it
/// touches are told by their index. The list scrolls while the pointer stays
/// near its top or bottom edge. Touch and pen scroll as before.
class SelectionFrame extends StatefulWidget {
  const SelectionFrame({
    required this.builder,
    required this.onStart,
    required this.onSpan,
    required this.onEnd,
    super.key,
  });

  /// Builds the list with the controller it must scroll by; each row is
  /// wrapped in [SelectionFrame.row].
  final Widget Function(BuildContext context, ScrollController controller)
  builder;

  /// A frame begins to be dragged; [adding] tells whether Ctrl or Cmd was
  /// held when the button went down.
  final void Function({required bool adding}) onStart;

  /// The frame spans the rows [from] to [to], by index.
  final void Function(int from, int to) onSpan;
  final VoidCallback onEnd;

  /// Marks [child] as the row at [index], so a frame can find it.
  static Widget row(int index, Widget child) => MetaData(
    metaData: _FrameRow(index),
    behavior: HitTestBehavior.translucent,
    child: child,
  );

  @override
  State<SelectionFrame> createState() => _SelectionFrameState();
}

class _FrameRow {
  const _FrameRow(this.index);

  final int index;
}

class _SelectionFrameState extends State<SelectionFrame> {
  final _controller = ScrollController();

  /// Within this distance of an edge the list scrolls on its own.
  static const _edge = AppSpace.s8;
  static const _step = AppSpace.s3;
  static const _tick = Duration(milliseconds: 16);

  int? _pointer;
  Offset? _downAt;
  double _downScroll = 0;
  bool _dragging = false;
  bool _adding = false;
  Offset _at = Offset.zero;
  int? _from;
  int? _to;
  Timer? _scroller;

  @override
  void dispose() {
    _scroller?.cancel();
    _controller.dispose();
    super.dispose();
  }

  void _down(PointerDownEvent event) {
    if (event.kind != PointerDeviceKind.mouse ||
        event.buttons != kPrimaryMouseButton) {
      return;
    }
    _pointer = event.pointer;
    _downAt = event.localPosition;
    _downScroll = _offset;
    _from = _rowAt(event.localPosition);
    final keys = HardwareKeyboard.instance;
    _adding = keys.isControlPressed || keys.isMetaPressed;
  }

  void _move(PointerMoveEvent event) {
    final downAt = _downAt;
    if (event.pointer != _pointer || downAt == null) return;
    _at = event.localPosition;
    if (!_dragging) {
      if ((_at - downAt).distance < kTouchSlop) return;
      _dragging = true;
      widget.onStart(adding: _adding);
    }
    _follow();
    _scrollNearEdge();
  }

  void _up(PointerEvent event) {
    if (event.pointer != _pointer) return;
    if (_dragging) widget.onEnd();
    _scroller?.cancel();
    _scroller = null;
    setState(() {
      _pointer = null;
      _downAt = null;
      _dragging = false;
      _from = null;
      _to = null;
    });
  }

  /// Finds the row under the pointer and reports the span.
  void _follow() {
    final row = _rowAt(_at) ?? _to;
    _from ??= row;
    _to = row;
    final from = _from;
    if (from != null && row != null) widget.onSpan(from, row);
    setState(() {});
  }

  void _scrollNearEdge() {
    final height = context.size?.height ?? 0;
    final near = _at.dy < _edge || _at.dy > height - _edge;
    if (!near) {
      _scroller?.cancel();
      _scroller = null;
      return;
    }
    _scroller ??= Timer.periodic(_tick, (_) {
      if (!_controller.hasClients) return;
      final position = _controller.position;
      final step = _at.dy < _edge ? -_step : _step;
      final target = (position.pixels + step).clamp(
        position.minScrollExtent,
        position.maxScrollExtent,
      );
      if (target == position.pixels) return;
      _controller.jumpTo(target);
      _follow();
    });
  }

  double get _offset => _controller.hasClients ? _controller.offset : 0;

  int? _rowAt(Offset local) {
    final box = context.findRenderObject();
    if (box is! RenderBox || !box.hasSize) return null;
    final inside = Offset(
      local.dx.clamp(1, box.size.width - 1),
      local.dy.clamp(1, box.size.height - 1),
    );
    final result = HitTestResult();
    WidgetsBinding.instance.hitTestInView(
      result,
      box.localToGlobal(inside),
      View.of(context).viewId,
    );
    for (final entry in result.path) {
      final target = entry.target;
      if (target is RenderMetaData && target.metaData is _FrameRow) {
        return (target.metaData as _FrameRow).index;
      }
    }
    return null;
  }

  @override
  Widget build(BuildContext context) {
    final downAt = _downAt;
    return Listener(
      behavior: HitTestBehavior.translucent,
      onPointerDown: _down,
      onPointerMove: _move,
      onPointerUp: _up,
      onPointerCancel: _up,
      child: Stack(
        children: [
          Positioned.fill(child: widget.builder(context, _controller)),
          if (_dragging && downAt != null)
            Positioned.fromRect(
              rect: Rect.fromPoints(
                downAt.translate(0, _downScroll - _offset),
                _at,
              ),
              child: const IgnorePointer(child: _FrameBox()),
            ),
        ],
      ),
    );
  }
}

class _FrameBox extends StatelessWidget {
  const _FrameBox();

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      color: AppColors.action.withValues(alpha: 0.12),
      border: Border.all(
        color: AppColors.action.withValues(alpha: 0.7),
        width: AppSize.borderWidth,
      ),
      borderRadius: BorderRadius.circular(AppRadius.small / 2),
    ),
  );
}
