import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../features/player/player_controller.dart';
import '../features/player/scrub_hold.dart';
import '../features/waveform/overview_waveform.dart';
import '../features/waveform/waveform_source.dart';

/// The overview of the loaded recording wired to the shared player: dragging it
/// scrubs like every other control that moves the position.
class TransportOverview extends ConsumerStatefulWidget {
  const TransportOverview({
    required this.recordingId,
    required this.lengthMs,
    required this.enabled,
    super.key,
  });

  final int? recordingId;

  /// `null` until the recording is scanned.
  final int? lengthMs;
  final bool enabled;

  @override
  ConsumerState<TransportOverview> createState() => _TransportOverviewState();
}

class _TransportOverviewState extends ConsumerState<TransportOverview> {
  /// Where the playhead is while the user moves it; `null` shows the shared
  /// position.
  double? _dragMs;

  late final ScrubHold _scrub = ScrubHold(
    onScrub: (position) => _player.scrub(position),
    onScrubEnd: (position) => _player.endScrub(position),
    onHold: (position) => _player.hold(
      position,
      running: ref.read(playerStateProvider).value?.running ?? false,
    ),
    onHoldEnd: (position) => _player.endHold(position),
  );

  PlayerController get _player => ref.read(playerControllerProvider);

  @override
  void dispose() {
    _scrub.dispose();
    super.dispose();
  }

  void _drag(double ms) {
    setState(() => _dragMs = ms);
    _scrub.moved(ms.round());
  }

  void _dragEnd() {
    final last = _dragMs;
    if (last == null) return;
    setState(() => _dragMs = null);
    _scrub.released(last.round());
  }

  @override
  Widget build(BuildContext context) {
    final id = widget.recordingId;
    final length = widget.lengthMs;
    final waveform = id == null
        ? null
        : ref
              .watch(
                recordingWaveformProvider((
                  recordingId: id,
                  scanned: length != null,
                )),
              )
              .value;
    final position = ref.watch(playerPositionProvider).value ?? 0;
    final enabled = widget.enabled && id != null;
    return OverviewWaveform(
      data: waveform?.data,
      lengthMs: waveform?.lengthMs ?? length,
      positionMs: _dragMs ?? position.toDouble(),
      onTapAt: enabled ? (ms) => _player.seek(ms.round()) : null,
      onDrag: enabled ? _drag : null,
      onDragEnd: enabled ? _dragEnd : null,
    );
  }
}
