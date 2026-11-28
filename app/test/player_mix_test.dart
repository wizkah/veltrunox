import 'package:flutter/gestures.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/app.dart';
import 'package:veltrunox_app/app_shell/shell_destination.dart';
import 'package:veltrunox_app/features/connection/connection_controller.dart';
import 'package:veltrunox_app/features/connection/connection_source.dart';
import 'package:veltrunox_app/features/connection/connection_status.dart';
import 'package:veltrunox_app/features/library/library_controller.dart';
import 'package:veltrunox_app/features/library/recording_source.dart';
import 'package:veltrunox_app/features/library/recording_summary.dart';
import 'package:veltrunox_app/features/markers/marker_controller.dart';
import 'package:veltrunox_app/features/mixer/mix_strip.dart';
import 'package:veltrunox_app/features/mixer/mixer_source.dart';
import 'package:veltrunox_app/features/player/player_controller.dart';
import 'package:veltrunox_app/features/player/player_panels.dart';
import 'package:veltrunox_app/features/player/player_state.dart';
import 'package:veltrunox_app/features/player/tempo_controls.dart';
import 'package:veltrunox_app/features/waveform/waveform_panel.dart';
import 'package:veltrunox_app/features/waveform/waveform_source.dart';

import 'fake_access_source.dart';
import 'fake_marker_source.dart';
import 'fake_mixer_source.dart';
import 'fake_player_source.dart';
import 'fake_waveform_source.dart';
import 'no_recording_actions.dart';

class _Recordings with NoRecordingActions implements RecordingSource {
  _Recordings({required this.hasStems});

  final bool hasStems;

  @override
  Future<List<RecordingSummary>> listRecordings() async => [
    RecordingSummary(
      id: 1,
      title: 'Soundcheck',
      lengthMs: 180000,
      hasStems: hasStems,
    ),
  ];

  @override
  Stream<int> analysisChanges() => const Stream.empty();
}

class _Connection implements ConnectionSource {
  @override
  Stream<ConnectionStatus> watch() => Stream.value(ConnectionStatus.connected);

  @override
  Future<void> reconnect() async {}
}

PlayerState _state({
  bool mix = true,
  double speed = 1,
  List<StemChannel> channels = const [],
}) => PlayerState(
  recordingId: 1,
  running: false,
  speed: speed,
  tuningHz: 440,
  keyShiftSemitones: 0,
  volumePercent: 80,
  stemsEnabled: mix,
  stemChannels: channels,
);

Future<(FakePlayerSource, ProviderContainer)> _pump(
  WidgetTester tester, {
  PlayerState? state,
  List<String> stems = const ['drums', 'bass', 'vocals', 'other'],
  double width = 1400,
  bool openMix = true,
}) async {
  tester.view.physicalSize = Size(width, 1100);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final player = FakePlayerSource();
  final container = ProviderContainer(
    overrides: [
      playerSourceProvider.overrideWithValue(player),
      recordingSourceProvider.overrideWithValue(
        _Recordings(hasStems: stems.isNotEmpty),
      ),
      markerSourceProvider.overrideWithValue(FakeMarkerSource([])),
      waveformSourceProvider.overrideWithValue(FakeWaveformSource()),
      mixerSourceProvider.overrideWithValue(FakeStemSource(stems)),
      connectionSourceProvider.overrideWithValue(_Connection()),
      ...signedInAs(),
    ],
  );
  addTearDown(container.dispose);
  container
      .read(shellDestinationProvider.notifier)
      .select(ShellDestination.player);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: container,
      child: const VeltrunoxApp(),
    ),
  );
  await tester.pumpAndSettle();
  player.states.add(state ?? _state());
  await tester.pumpAndSettle();
  if (openMix) {
    await tester.tap(_mixSide);
    await tester.pumpAndSettle();
  }
  return (player, container);
}

/// The "Mix" side of the player's switch, not the one of the transport bar.
Finder get _mixSide => find.descendant(
  of: find.byType(SegmentedButton<PlayerPanel>),
  matching: find.text('Mix'),
);

void main() {
  testWidgets('switches between tempo/pitch and one strip per stem, without '
      'moving the waveform', (tester) async {
    await _pump(tester, openMix: false);
    expect(find.byType(TempoControls), findsOneWidget);
    expect(find.byType(MixStrip), findsNothing);
    final before = tester.getRect(find.byType(WaveformPanel));

    await tester.tap(_mixSide);
    await tester.pumpAndSettle();

    expect(find.byType(MixStrip), findsNWidgets(4));
    expect(find.byType(TempoControls), findsNothing);
    expect(tester.getRect(find.byType(WaveformPanel)), before);
  });

  testWidgets('the strips act on the shared mix', (tester) async {
    final (player, _) = await _pump(tester);

    await tester.tap(find.text('S').first);
    await tester.tap(find.text('M').last);
    await tester.drag(
      find.descendant(
        of: find.byType(MixStrip).first,
        matching: find.byType(Slider),
      ),
      const Offset(0, 40),
    );
    await tester.pump(const Duration(milliseconds: 100));

    expect(player.calls.take(2), ['stemSolo 0 true', 'stemMuted 3 true']);
    expect(player.calls.last, startsWith('stemVolume 0 '));
  });

  testWidgets('a fader is dragged up and down, not just tapped', (
    tester,
  ) async {
    final (player, _) = await _pump(tester);
    final fader = find.descendant(
      of: find.byType(MixStrip).first,
      matching: find.byType(Slider),
    );
    final box = tester.getRect(
      find.descendant(
        of: find.byType(MixStrip).first,
        matching: find.byType(RotatedBox),
      ),
    );
    expect(fader, findsOneWidget);

    final gesture = await tester.startGesture(
      box.topCenter + const Offset(0, 10),
      kind: PointerDeviceKind.mouse,
    );
    for (var step = 0; step < 10; step++) {
      await gesture.moveBy(const Offset(0, 10));
      await tester.pump(const Duration(milliseconds: 20));
    }
    await gesture.up();
    await tester.pump(const Duration(milliseconds: 100));

    final last = int.parse(player.calls.last.split(' ').last);
    expect(player.calls.last, startsWith('stemVolume 0 '));
    expect(last, lessThan(30));
  });

  testWidgets('while the original plays the strips take no input', (
    tester,
  ) async {
    final (player, _) = await _pump(tester, state: _state(mix: false));

    expect(find.textContaining('Originalaufnahme'), findsOneWidget);
    await tester.tap(find.text('S').first);
    expect(player.calls, isEmpty);
  });

  testWidgets('without stems it says so and leads to their page', (
    tester,
  ) async {
    final (_, container) = await _pump(tester, stems: const []);

    expect(find.byType(MixStrip), findsNothing);
    await tester.tap(find.text('Zu den Spuren'));
    await tester.pump(const Duration(milliseconds: 300));
    expect(container.read(shellDestinationProvider), ShellDestination.stems);
  });

  testWidgets('marks the sides that differ from the original', (tester) async {
    final (player, _) = await _pump(tester, openMix: false);
    Finder mark(String side) =>
        find.bySemanticsLabel(RegExp('$side, abweichend vom Original'));
    expect(mark('Mix'), findsNothing);
    expect(mark('Wiedergabe'), findsNothing);

    player.states.add(
      _state(
        speed: 0.8,
        channels: const [StemChannel(), StemChannel(muted: true)],
      ),
    );
    await tester.pumpAndSettle();

    expect(mark('Mix'), findsOneWidget);
    expect(mark('Wiedergabe'), findsOneWidget);
  });

  testWidgets('keeps the chosen side when the page is left', (tester) async {
    final (_, container) = await _pump(tester);
    final shell = container.read(shellDestinationProvider.notifier);

    shell.select(ShellDestination.library);
    await tester.pumpAndSettle();
    shell.select(ShellDestination.player);
    await tester.pumpAndSettle();

    expect(find.byType(MixStrip), findsNWidgets(4));
  });

  testWidgets('more stems than fit scroll sideways on a phone', (tester) async {
    await _pump(
      tester,
      width: 390,
      stems: const ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'],
    );

    expect(tester.takeException(), isNull);
    expect(
      tester.getSize(find.byType(MixStrip).first).width,
      MixStrip.minWidth,
    );
  });
}
