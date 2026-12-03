import 'dart:async';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/app.dart';
import 'package:veltrunox_app/features/access/access_models.dart';
import 'package:veltrunox_app/features/connection/connection_controller.dart';
import 'package:veltrunox_app/features/connection/connection_source.dart';
import 'package:veltrunox_app/features/connection/connection_status.dart';
import 'package:veltrunox_app/features/library/analysis_info.dart';
import 'package:veltrunox_app/features/library/library_controller.dart';
import 'package:veltrunox_app/features/library/library_selection.dart';
import 'package:veltrunox_app/features/library/library_texts.dart';
import 'package:veltrunox_app/features/library/recording_source.dart';
import 'package:veltrunox_app/features/library/recording_summary.dart';
import 'package:veltrunox_app/features/mixer/mixer_source.dart';
import 'package:veltrunox_app/features/mixer/stem_models.dart';
import 'package:veltrunox_app/features/player/player_controller.dart';
import 'package:veltrunox_app/features/waveform/waveform_source.dart';

import 'fake_access_source.dart';
import 'fake_player_source.dart';
import 'no_recording_actions.dart';

class _Recordings with NoRecordingActions implements RecordingSource {
  _Recordings(this.recordings);

  final List<RecordingSummary> recordings;

  @override
  Future<List<RecordingSummary>> listRecordings() async => recordings;

  @override
  Stream<int> analysisChanges() => const Stream.empty();

  @override
  Stream<void> libraryChanges() => const Stream.empty();
}

class _Connected implements ConnectionSource {
  @override
  Stream<ConnectionStatus> watch() => Stream.value(ConnectionStatus.connected);

  @override
  Future<void> reconnect() async {}
}

/// Recording 2 has Demucs stems already, unless [sets] says otherwise; every
/// split and every request for regions is noted.
class _Splits implements MixerSource {
  _Splits({
    this.sets = const {
      2: ['demucs4'],
    },
  });

  final Map<int, List<String>> sets;
  final requested = <String>[];

  @override
  Future<StemOverview> stems(int recordingId) async => StemOverview(
    analysisAvailable: true,
    splitModels: const {'demucs4', 'bs4'},
    findsStructure: true,
    sets: sets[recordingId] ?? const [],
  );

  @override
  Future<void> split(int recordingId, SplitModel model) async =>
      requested.add('$recordingId ${model.name}');

  @override
  Future<void> createRegions(int recordingId) async =>
      requested.add('$recordingId regions');
  @override
  Future<LoadedWaveform?> waveform(int recordingId, int stem) async => null;
  @override
  Future<ImportedStems> importPackage(Uint8List package) =>
      throw UnimplementedError();
  @override
  Future<Uint8List> exportPackage(int recordingId) =>
      throw UnimplementedError();
  @override
  Future<void> select(int recordingId, String set) async {}
  @override
  Future<void> remove(int recordingId, String set) async {}
}

const _manager = Rights(
  role: UserRole.user,
  userName: 'ann',
  canManageRecordings: true,
);

final _four = [
  for (final (id, title) in [(1, 'Alpha'), (2, 'Bravo'), (3, 'Charlie')])
    RecordingSummary(id: id, title: title),
  const RecordingSummary(
    id: 4,
    title: 'Delta',
    split: AnalysisInfo(status: AnalysisStatus.running, percent: 40),
  ),
];

Future<_Splits> _show(
  WidgetTester tester, {
  double width = 1400,
  Rights rights = _manager,
  _Splits? splits,
  List<RecordingSummary>? recordings,
}) async {
  tester.view.physicalSize = Size(width, 900);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  splits ??= _Splits();
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        playerSourceProvider.overrideWithValue(FakePlayerSource()),
        recordingSourceProvider.overrideWithValue(
          _Recordings(recordings ?? _four),
        ),
        mixerSourceProvider.overrideWithValue(splits),
        connectionSourceProvider.overrideWithValue(_Connected()),
        ...signedInAs(rights),
      ],
      child: const VeltrunoxApp(),
    ),
  );
  await _frames(tester);
  return splits;
}

/// A running split shows a bar that never settles, so settle by frames.
Future<void> _frames(WidgetTester tester) async {
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 300));
}

Future<void> _clickWith(
  WidgetTester tester,
  String title,
  List<LogicalKeyboardKey> keys,
) async {
  for (final key in keys) {
    await tester.sendKeyDownEvent(key);
  }
  await tester.tap(find.text(title));
  for (final key in keys.reversed) {
    await tester.sendKeyUpEvent(key);
  }
  await _frames(tester);
}

void main() {
  group('the selection', () {
    const listed = [1, 2, 3, 4, 5];
    LibrarySelectionController controller(ProviderContainer container) =>
        container.read(librarySelectionProvider.notifier);
    Set<int> chosen(ProviderContainer container) =>
        container.read(librarySelectionProvider).ids;

    test(
      'a click chooses one, Ctrl toggles, Shift extends from the anchor',
      () {
        final container = ProviderContainer();
        addTearDown(container.dispose);
        controller(container).click(2, SelectionClick.only, listed);
        controller(container).click(4, SelectionClick.toggle, listed);
        expect(chosen(container), {2, 4});
        controller(container).click(2, SelectionClick.toggle, listed);
        expect(chosen(container), {4});
        // The last click is the anchor.
        controller(container).click(1, SelectionClick.range, listed);
        expect(chosen(container), {1, 2});
        controller(container).click(5, SelectionClick.toggle, listed);
        controller(container).click(4, SelectionClick.addRange, listed);
        expect(chosen(container), {1, 2, 4, 5});
      },
    );

    test('a frame replaces the selection, or adds to it', () {
      final container = ProviderContainer();
      addTearDown(container.dispose);
      controller(container).click(5, SelectionClick.only, listed);
      controller(container)
        ..startFrame(adding: false)
        ..frame(1, 3, listed)
        ..frame(1, 2, listed)
        ..endFrame();
      expect(chosen(container), {1, 2});
      controller(container)
        ..startFrame(adding: true)
        ..frame(4, 5, listed)
        ..endFrame();
      expect(chosen(container), {1, 2, 4, 5});
      expect(container.read(librarySelectionProvider).among([5, 3, 1]), [5, 1]);
    });
  });

  testWidgets('Ctrl and Shift clicks choose several and offer to split them', (
    tester,
  ) async {
    await _show(tester);
    await tester.tap(find.text('Alpha'));
    await _frames(tester);
    expect(find.text('Im Player öffnen'), findsOneWidget);

    await _clickWith(tester, 'Charlie', [LogicalKeyboardKey.shiftLeft]);
    expect(find.text('3 Aufnahmen ausgewählt'), findsOneWidget);
    expect(find.text('Im Player öffnen'), findsNothing);

    await _clickWith(tester, 'Bravo', [LogicalKeyboardKey.controlLeft]);
    expect(find.text('2 Aufnahmen ausgewählt'), findsOneWidget);
    await _clickWith(tester, 'Charlie', [LogicalKeyboardKey.metaLeft]);
    // Down to one, the details follow it.
    expect(find.text('Im Player öffnen'), findsOneWidget);
    await _clickWith(tester, 'Delta', [LogicalKeyboardKey.controlLeft]);
    expect(find.text('2 Aufnahmen ausgewählt'), findsOneWidget);

    await tester.tap(find.byTooltip('Auswahl aufheben'));
    await _frames(tester);
    expect(find.textContaining('ausgewählt'), findsNothing);
  });

  testWidgets('splitting queues a job per recording and model and skips '
      'existing stems', (tester) async {
    final splits = await _show(tester);
    await tester.tap(find.text('Alpha'));
    await _frames(tester);
    await _clickWith(tester, 'Charlie', [LogicalKeyboardKey.shiftLeft]);

    final split = find.widgetWithText(FilledButton, 'Aufteilen');
    expect(tester.widget<FilledButton>(split).onPressed, isNull);

    await tester.tap(find.text('Modelle wählen'));
    await _frames(tester);
    await tester.tap(find.text('Demucs: 4 Spuren'));
    await tester.tap(find.text('BS-RoFormer: 4 Spuren'));
    await _frames(tester);
    // Ticking keeps the menu open; it closes on the way out.
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await _frames(tester);

    expect(find.text('2 Modelle'), findsOneWidget);
    await tester.tap(find.text('Aufteilen (6 Aufträge)'));
    await _frames(tester);

    expect(splits.requested, [
      '1 demucs4',
      '1 bs4',
      '2 bs4',
      '3 demucs4',
      '3 bs4',
    ]);
    expect(
      find.text(
        '5 Aufträge eingereiht, 1 übersprungen (Spuren schon vorhanden)',
      ),
      findsOneWidget,
    );
  });

  testWidgets('a frame dragged with the mouse chooses the rows it spans', (
    tester,
  ) async {
    await _show(tester);
    final gesture = await tester.startGesture(
      tester.getCenter(find.text('Alpha')),
      kind: PointerDeviceKind.mouse,
      buttons: kPrimaryMouseButton,
    );
    await gesture.moveTo(tester.getCenter(find.text('Charlie')));
    await tester.pump();
    await gesture.up();
    await _frames(tester);

    expect(find.text('3 Aufnahmen ausgewählt'), findsOneWidget);
  });

  testWidgets('a frame dragged with Ctrl held adds to the selection', (
    tester,
  ) async {
    await _show(tester);
    await tester.tap(find.text('Alpha'));
    await _frames(tester);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    final gesture = await tester.startGesture(
      tester.getCenter(find.text('Charlie')),
      kind: PointerDeviceKind.mouse,
      buttons: kPrimaryMouseButton,
    );
    await gesture.moveTo(tester.getCenter(find.text('Delta')));
    await tester.pump();
    await gesture.up();
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await _frames(tester);

    expect(find.text('3 Aufnahmen ausgewählt'), findsOneWidget);
  });

  testWidgets('Ctrl+A chooses all listed recordings and Escape none', (
    tester,
  ) async {
    await _show(tester);
    await tester.tap(find.text('Alpha'));
    await _frames(tester);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await tester.sendKeyEvent(LogicalKeyboardKey.keyA);
    await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await _frames(tester);
    expect(find.text('4 Aufnahmen ausgewählt'), findsOneWidget);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await _frames(tester);
    expect(find.textContaining('ausgewählt'), findsNothing);
  });

  testWidgets('without the right to manage only the count shows', (
    tester,
  ) async {
    await _show(
      tester,
      rights: const Rights(role: UserRole.user, userName: 'ann'),
    );
    await tester.tap(find.text('Alpha'));
    await _frames(tester);
    await _clickWith(tester, 'Bravo', [LogicalKeyboardKey.controlLeft]);

    expect(find.text('2 Aufnahmen ausgewählt'), findsOneWidget);
    expect(find.text('Modelle wählen'), findsNothing);
  });

  testWidgets('on a narrow window the actions stand above the list', (
    tester,
  ) async {
    await _show(tester, width: 800);
    await _clickWith(tester, 'Alpha', [LogicalKeyboardKey.controlLeft]);
    await _clickWith(tester, 'Bravo', [LogicalKeyboardKey.controlLeft]);

    expect(find.text('2 Aufnahmen ausgewählt'), findsOneWidget);
    expect(find.text('Alpha'), findsOneWidget);
  });

  testWidgets('a split under way shows on its recording', (tester) async {
    await _show(tester);
    expect(find.text('Wird aufgeteilt … 40 %'), findsOneWidget);
  });

  test('a split stopped for lack of memory or disk says so', () {
    expect(
      LibraryTexts.splitFailed('stems_analysis_out_of_memory'),
      'Aufteilen fehlgeschlagen: '
      'Für die Analyse reichte der Arbeitsspeicher nicht.',
    );
    expect(
      LibraryTexts.splitFailed('stems_analysis_disk_full'),
      contains('Systemfestplatte fast voll'),
    );
  });

  testWidgets('regions are created behind the splits where there are or will '
      'be stems for them', (tester) async {
    final splits = await _show(tester);
    await tester.tap(find.text('Alpha'));
    await _frames(tester);
    await _clickWith(tester, 'Charlie', [LogicalKeyboardKey.shiftLeft]);

    await tester.tap(find.text('Modelle wählen'));
    await _frames(tester);
    await tester.tap(find.text('Demucs: 4 Spuren'));
    await tester.tap(find.text('Regionen erstellen'));
    await _frames(tester);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await _frames(tester);

    expect(find.text('Demucs: 4 Spuren + Regionen'), findsOneWidget);
    await tester.tap(find.text('Aufteilen (6 Aufträge)'));
    await _frames(tester);

    expect(splits.requested, [
      '1 demucs4',
      '1 regions',
      '2 regions',
      '3 demucs4',
      '3 regions',
    ]);
  });

  testWidgets('regions alone skip recordings without stems for them', (
    tester,
  ) async {
    final splits = await _show(
      tester,
      splits: _Splits(
        sets: {
          2: ['demucs6'],
          3: ['vocals'],
        },
      ),
    );
    await tester.tap(find.text('Alpha'));
    await _frames(tester);
    await _clickWith(tester, 'Charlie', [LogicalKeyboardKey.shiftLeft]);

    await tester.tap(find.text('Modelle wählen'));
    await _frames(tester);
    await tester.tap(find.text('Regionen erstellen'));
    await _frames(tester);
    await tester.sendKeyEvent(LogicalKeyboardKey.escape);
    await _frames(tester);

    await tester.tap(find.text('Regionen erstellen (3 Aufträge)'));
    await _frames(tester);

    expect(splits.requested, ['2 regions']);
    expect(
      find.text(
        '1 Auftrag eingereiht, 2 ohne Regionen (keine 4 oder 6 Spuren)',
      ),
      findsOneWidget,
    );
  });

  testWidgets('creating regions shows on its recording', (tester) async {
    await _show(
      tester,
      recordings: const [
        RecordingSummary(
          id: 1,
          title: 'Alpha',
          regions: AnalysisInfo(status: AnalysisStatus.queued),
        ),
        RecordingSummary(
          id: 2,
          title: 'Bravo',
          regions: AnalysisInfo(
            status: AnalysisStatus.failed,
            failure: 'stems_missing',
          ),
        ),
      ],
    );
    expect(find.text('Regionen erstellen wartet …'), findsOneWidget);
    expect(
      find.text(
        'Regionen erstellen fehlgeschlagen: Die Aufnahme hat keine Spuren.',
      ),
      findsOneWidget,
    );
  });
}
