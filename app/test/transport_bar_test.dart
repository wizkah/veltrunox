import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/app.dart';
import 'package:veltrunox_app/app_shell/shell_destination.dart';
import 'package:veltrunox_app/features/connection/connection_controller.dart';
import 'package:veltrunox_app/features/connection/connection_source.dart';
import 'package:veltrunox_app/features/connection/connection_status.dart';
import 'package:veltrunox_app/features/library/analysis_info.dart';
import 'package:veltrunox_app/features/library/library_controller.dart';
import 'package:veltrunox_app/features/library/library_screen.dart';
import 'package:veltrunox_app/features/library/recording_source.dart';
import 'package:veltrunox_app/features/library/recording_summary.dart';
import 'package:veltrunox_app/features/markers/marker_controller.dart';
import 'package:veltrunox_app/features/mixer/mixer_source.dart';
import 'package:veltrunox_app/features/player/mix_source_switch.dart';
import 'package:veltrunox_app/features/player/now_playing_label.dart';
import 'package:veltrunox_app/features/player/player_controller.dart';
import 'package:veltrunox_app/features/player/player_state.dart';
import 'package:veltrunox_app/features/player/transport_bar.dart';
import 'package:veltrunox_app/features/player/volume_control.dart';
import 'package:veltrunox_app/features/waveform/overview_waveform.dart';
import 'package:veltrunox_app/features/waveform/waveform_source.dart';

import 'fake_access_source.dart';
import 'fake_marker_source.dart';
import 'fake_mixer_source.dart';
import 'fake_player_source.dart';
import 'fake_waveform_source.dart';
import 'no_recording_actions.dart';
import 'waveform/waveform_core_test.dart' show loadCleanFixture;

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
      analysis: const AnalysisInfo(
        status: AnalysisStatus.done,
        values: AnalysisValues(
          tuningHz: 440,
          keyTonic: 4,
          keyMinor: false,
          tempoBpm: 120,
        ),
      ),
    ),
  ];

  @override
  Stream<int> analysisChanges() => const Stream.empty();
}

class _Connection implements ConnectionSource {
  _Connection(this.status);

  final ConnectionStatus status;

  @override
  Stream<ConnectionStatus> watch() => Stream.value(status);

  @override
  Future<void> reconnect() async {}
}

PlayerState _state({
  int? recording = 1,
  bool running = false,
  double speed = 1,
  int shift = 0,
}) => PlayerState(
  recordingId: recording,
  running: running,
  speed: speed,
  tuningHz: 440,
  keyShiftSemitones: shift,
  volumePercent: 40,
);

Future<FakePlayerSource> _pump(
  WidgetTester tester, {
  PlayerState? state,
  double width = 1400,
  bool hasStems = true,
  ConnectionStatus connection = ConnectionStatus.connected,
  ShellDestination destination = ShellDestination.player,
}) async {
  tester.view.physicalSize = Size(width, 1000);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final player = FakePlayerSource()..currentPosition = 30000;
  final container = ProviderContainer(
    overrides: [
      playerSourceProvider.overrideWithValue(player),
      recordingSourceProvider.overrideWithValue(
        _Recordings(hasStems: hasStems),
      ),
      markerSourceProvider.overrideWithValue(FakeMarkerSource([])),
      waveformSourceProvider.overrideWithValue(FakeWaveformSource()),
      connectionSourceProvider.overrideWithValue(_Connection(connection)),
      mixerSourceProvider.overrideWithValue(FakeStemSource(['drums'])),
      ...signedInAs(),
    ],
  );
  addTearDown(container.dispose);
  container.read(shellDestinationProvider.notifier).select(destination);
  await tester.pumpWidget(
    UncontrolledProviderScope(
      container: container,
      child: const VeltrunoxApp(),
    ),
  );
  await tester.pumpAndSettle();
  player.states.add(state ?? _state());
  // The stems page has no stems source here and keeps its spinner turning.
  if (destination == ShellDestination.stems) {
    await tester.pump(const Duration(milliseconds: 300));
  } else {
    await tester.pumpAndSettle();
  }
  return player;
}

Finder get _bar => find.byType(TransportBar);

Finder _inBar(Finder finder) => find.descendant(of: _bar, matching: finder);

Iterable<String> _scrubs(FakePlayerSource player) =>
    player.calls.where((call) => call.startsWith('endScrub'));

void main() {
  testWidgets('names the recording with the values that sound now', (
    tester,
  ) async {
    await _pump(tester);
    expect(_inBar(find.text('Soundcheck')), findsOneWidget);
    expect(_inBar(find.text('E-Dur · 120,0 bpm · 3:00')), findsOneWidget);
  });

  testWidgets('marks values that differ from the original', (tester) async {
    await _pump(tester, state: _state(speed: 0.75, shift: -2));
    expect(
      _inBar(
        find.textContaining(
          'D-Dur, abweichend vom Original · 90,0 bpm, abweichend vom Original',
        ),
      ),
      findsOneWidget,
    );
  });

  testWidgets('play, pause and restart act on the shared player', (
    tester,
  ) async {
    final player = await _pump(tester);
    await tester.tap(_inBar(find.byTooltip('Abspielen')));
    player.states.add(_state(running: true));
    await tester.pump();
    await tester.pump();
    await tester.tap(_inBar(find.byTooltip('Pause')));
    await tester.tap(_inBar(find.byTooltip('Zum Anfang')));
    expect(player.calls, ['play', 'pause', 'seek 0']);
  });

  testWidgets('without a recording there is only the library', (tester) async {
    final player = await _pump(tester, state: _state(recording: null));
    expect(_inBar(find.text('Keine Aufnahme gewählt')), findsOneWidget);
    expect(find.byType(LibraryScreen), findsOneWidget);
    expect(find.text('Zur Bibliothek'), findsNothing);
    await tester.tap(_inBar(find.byTooltip('Abspielen')), warnIfMissed: false);
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    expect(player.calls, isEmpty);

    for (final place in ['Player', 'Spuren']) {
      await tester.tap(find.text(place), warnIfMissed: false);
      await tester.pumpAndSettle();
      expect(find.byType(LibraryScreen), findsOneWidget, reason: place);
    }

    // Once the server has loaded one, the chosen place shows.
    player.states.add(_state());
    await tester.pumpAndSettle();
    expect(find.byType(LibraryScreen), findsNothing);

    player.states.add(_state(recording: null));
    await tester.pumpAndSettle();
    expect(find.byType(LibraryScreen), findsOneWidget);
  });

  testWidgets('nothing the user does reaches a lost server (D-22)', (
    tester,
  ) async {
    final player = await _pump(
      tester,
      connection: ConnectionStatus.disconnected,
    );
    await tester.tap(_inBar(find.byTooltip('Abspielen')), warnIfMissed: false);
    await tester.tapAt(tester.getCenter(find.byKey(overviewWaveformKey)));
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    expect(player.calls, isEmpty);
  });

  testWidgets('stays on every page, where space plays', (tester) async {
    for (final destination in ShellDestination.values) {
      final player = await _pump(tester, destination: destination);
      expect(_bar, findsOneWidget, reason: destination.name);
      await tester.sendKeyEvent(LogicalKeyboardKey.space);
      expect(player.calls, ['play'], reason: destination.name);
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('space stays with a focused text input', (tester) async {
    final player = await _pump(tester, destination: ShellDestination.library);
    await tester.tap(find.byType(TextField).first);
    await tester.pump();
    await tester.sendKeyEvent(LogicalKeyboardKey.space);
    expect(player.calls, isEmpty);
  });

  testWidgets('the title leads to the player', (tester) async {
    await _pump(tester, destination: ShellDestination.library);
    await tester.tap(_inBar(find.byType(NowPlayingLabel)));
    await tester.pumpAndSettle();
    expect(find.text('Markierungen'), findsOneWidget);
  });

  testWidgets('chooses between the original and the mix', (tester) async {
    final player = await _pump(tester);
    await tester.tap(_inBar(find.text('Mix')));
    expect(player.calls, ['stems true']);
  });

  testWidgets('without stems the mix cannot be chosen, and why is said', (
    tester,
  ) async {
    final player = await _pump(tester, hasStems: false);
    await tester.tap(_inBar(find.text('Mix')), warnIfMissed: false);
    expect(player.calls, isEmpty);
    expect(find.byTooltip('Noch nicht getrennt'), findsOneWidget);
  });

  testWidgets('the volume opens upright at the right edge', (tester) async {
    final player = await _pump(tester);
    expect(find.byKey(volumeSliderKey), findsNothing);

    await tester.tap(find.byTooltip('Lautstärke: 40 %'));
    await tester.pumpAndSettle();
    final slider = tester.getRect(find.byKey(volumeSliderKey));
    expect(slider.right, greaterThan(1400 - 112));
    expect(find.text('40 %'), findsOneWidget);

    player.states.add(_state());
    await tester.drag(find.byKey(volumeSliderKey), const Offset(0, 60));
    await tester.pump(const Duration(milliseconds: 100));
    expect(player.calls.last, startsWith('volume '));
    expect(int.parse(player.calls.last.split(' ').last), lessThan(40));

    await tester.tapAt(const Offset(100, 500));
    await tester.pumpAndSettle();
    expect(find.byKey(volumeSliderKey), findsNothing);
  });

  group('overview', () {
    testWidgets('a tap moves the position without playing', (tester) async {
      final player = await _pump(tester);
      await tester.tapAt(tester.getCenter(find.byKey(overviewWaveformKey)));
      await tester.pump();
      // Half of the recording the waveform covers.
      final half = loadCleanFixture().durationMs / 2;
      expect(player.calls, ['seek ${half.round()}']);
    });

    testWidgets('a drag scrubs and ends at the final position', (tester) async {
      final player = await _pump(tester);
      final gesture = await tester.startGesture(
        tester.getCenter(find.byKey(overviewWaveformKey)),
      );
      await gesture.moveBy(const Offset(40, 0));
      await tester.pump();
      expect(player.calls.where((c) => c.startsWith('scrub ')), isNotEmpty);
      expect(_scrubs(player), isEmpty);
      await gesture.up();
      await tester.pump();
      expect(player.calls.last, startsWith('endScrub '));
    });

    testWidgets('holding still previews a stopped recording', (tester) async {
      final player = await _pump(tester);
      final gesture = await tester.startGesture(
        tester.getCenter(find.byKey(overviewWaveformKey)),
      );
      await gesture.moveBy(const Offset(40, 0));
      await tester.pump(const Duration(milliseconds: 200));
      expect(player.calls.last, 'play');
      player.states.add(_state(running: true));
      await tester.pump();
      await tester.pump();
      // The preview does not show as playing.
      expect(_inBar(find.byTooltip('Abspielen')), findsOneWidget);
      await gesture.up();
      await tester.pump();
      expect(player.calls.sublist(player.calls.length - 2), [
        'pause',
        startsWith('endScrub '),
      ]);
    });
  });

  group('by width', () {
    Offset centre(WidgetTester tester, Finder finder) =>
        tester.getCenter(_inBar(finder));

    testWidgets('wide: everything in one row', (tester) async {
      await _pump(tester);
      final play = centre(tester, find.byTooltip('Abspielen'));
      final overview = centre(tester, find.byKey(overviewWaveformKey));
      final source = centre(tester, find.byType(MixSourceSwitch));
      expect(overview.dy, moreOrLessEquals(play.dy, epsilon: 4));
      expect(source.dy, moreOrLessEquals(play.dy, epsilon: 4));
      expect(overview.dx, greaterThan(play.dx));
      expect(source.dx, greaterThan(overview.dx));
    });

    testWidgets('narrower: the overview takes a second row', (tester) async {
      await _pump(tester, width: 1199);
      final play = centre(tester, find.byTooltip('Abspielen'));
      expect(
        centre(tester, find.byKey(overviewWaveformKey)).dy,
        greaterThan(play.dy + 30),
      );
      expect(tester.takeException(), isNull);
    });

    for (final width in [600.0, 800.0, 900.0, 1199.0]) {
      testWidgets('fits without overflow at $width px', (tester) async {
        await _pump(tester, width: width);
        expect(tester.takeException(), isNull);
      });
    }

    testWidgets('phone: above the navigation, the rest in a sheet', (
      tester,
    ) async {
      final player = await _pump(tester, width: 390);
      expect(tester.takeException(), isNull);
      expect(
        tester.getBottomLeft(_bar).dy,
        lessThanOrEqualTo(tester.getTopLeft(find.byType(NavigationBar)).dy),
      );
      expect(find.byKey(volumeSliderKey), findsNothing);
      await tester.tap(find.byTooltip('Weitere Bedienelemente'));
      await tester.pumpAndSettle();
      expect(find.byKey(volumeSliderKey), findsOneWidget);
      await tester.tap(find.text('Bis Ende'));
      expect(player.calls, ['playMode toRegionEnd']);
    });
  });
}
