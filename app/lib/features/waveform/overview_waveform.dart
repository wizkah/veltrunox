import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/clock_format.dart';
import 'time_viewport.dart';
import 'waveform_data.dart';
import 'waveform_renderer.dart';
import 'waveform_texts.dart';

/// Identifies the overview of the whole recording.
const overviewWaveformKey = ValueKey('overview-waveform');

/// The whole recording with its playhead. A tap reports a position to jump to,
/// a drag the positions along the way and the one let go at. Without [data] a
/// plain position line is used the same way. Without callbacks (or without a
/// length) it takes no input.
class OverviewWaveform extends StatelessWidget {
  const OverviewWaveform({
    required this.positionMs,
    this.data,
    this.lengthMs,
    this.onTapAt,
    this.onDrag,
    this.onDragEnd,
    super.key = overviewWaveformKey,
  });

  final WaveformData? data;
  final int? lengthMs;
  final double positionMs;
  final ValueChanged<double>? onTapAt;
  final ValueChanged<double>? onDrag;
  final VoidCallback? onDragEnd;

  static const height = AppSize.touchTarget;

  /// What an arrow key or an assistive step moves.
  static const _stepMs = 5000.0;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, constraints) {
      final width = constraints.maxWidth;
      final length = lengthMs ?? 0;
      final known = length > 0 && width > 0;
      final enabled = known && onTapAt != null;
      final shown = known ? positionMs.clamp(0, length).toDouble() : 0.0;
      double timeAt(double x) => (x / width).clamp(0.0, 1.0) * length;
      void step(double by) =>
          onTapAt?.call((shown + by).clamp(0, length).toDouble());
      return Semantics(
        slider: true,
        enabled: enabled,
        label: WaveformTexts.position,
        value: formatClock(shown.round()),
        increasedValue: formatClock((shown + _stepMs).clamp(0, length).round()),
        decreasedValue: formatClock((shown - _stepMs).clamp(0, length).round()),
        onIncrease: enabled ? () => step(_stepMs) : null,
        onDecrease: enabled ? () => step(-_stepMs) : null,
        child: FocusableActionDetector(
          enabled: enabled,
          shortcuts: const {
            SingleActivator(LogicalKeyboardKey.arrowRight): _StepIntent(1),
            SingleActivator(LogicalKeyboardKey.arrowLeft): _StepIntent(-1),
          },
          actions: {
            _StepIntent: CallbackAction<_StepIntent>(
              onInvoke: (intent) {
                step(intent.direction * _stepMs);
                return null;
              },
            ),
          },
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTapUp: enabled
                ? (tap) => onTapAt?.call(timeAt(tap.localPosition.dx))
                : null,
            onHorizontalDragStart: enabled
                ? (drag) => onDrag?.call(timeAt(drag.localPosition.dx))
                : null,
            onHorizontalDragUpdate: enabled
                ? (drag) => onDrag?.call(timeAt(drag.localPosition.dx))
                : null,
            onHorizontalDragEnd: enabled ? (_) => onDragEnd?.call() : null,
            onHorizontalDragCancel: enabled ? onDragEnd : null,
            child: SizedBox(
              width: width,
              height: height,
              child: ExcludeSemantics(
                child: Stack(
                  children: [
                    _stage(width, length, shown),
                    if (known)
                      Positioned(
                        left: (shown / length * width).clamp(0, width - 2),
                        top: 0,
                        bottom: 0,
                        width: 2,
                        child: const ColoredBox(color: AppColors.action),
                      ),
                  ],
                ),
              ),
            ),
          ),
        ),
      );
    },
  );

  Widget _stage(double width, int length, double shown) {
    final loaded = data;
    if (loaded == null || length <= 0 || width <= 0) {
      return const Center(
        child: ColoredBox(
          color: AppColors.border,
          child: SizedBox(width: double.infinity, height: AppSpace.s1),
        ),
      );
    }
    return WaveformRenderer(
      data: loaded,
      viewport: TimeViewport.fit(durationMs: length, widthPx: width),
      height: height,
      playedMs: shown,
    );
  }
}

class _StepIntent extends Intent {
  const _StepIntent(this.direction);

  final int direction;
}
