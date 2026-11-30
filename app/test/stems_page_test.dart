import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/composition/stem_board.dart';
import 'package:veltrunox_app/features/mixer/mixer_source.dart';
import 'package:veltrunox_app/features/mixer/split_menu_button.dart';
import 'package:veltrunox_app/features/mixer/stem_set_picker.dart';
import 'package:veltrunox_app/features/mixer/stem_actions_bar.dart';
import 'package:veltrunox_app/features/mixer/stem_controls.dart';
import 'package:veltrunox_app/features/mixer/stem_models.dart';
import 'package:veltrunox_app/features/player/player_controller.dart';
import 'package:veltrunox_app/features/player/player_state.dart';
import 'package:veltrunox_app/features/waveform/playhead.dart';
import 'package:veltrunox_app/features/waveform/waveform_renderer.dart';
import 'package:veltrunox_app/features/waveform/waveform_source.dart';

import 'fake_player_source.dart';

class _NoWaveforms implements MixerSource {
  @override
  Future<StemOverview> stems(int recordingId) async => const StemOverview();

  @override
  Future<void> split(int recordingId, SplitModel model) async {}

  @override
  Future<void> createRegions(int recordingId) async {}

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

void main() {
  const stems = [Stem(name: 'drums', key: 'a'), Stem(name: 'bass', key: 'b')];

  Future<FakePlayerSource> show(
    WidgetTester tester, {
    required bool enabled,
    double width = 1200,
  }) async {
    final player = FakePlayerSource();
    tester.view.physicalSize = Size(width, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          playerSourceProvider.overrideWithValue(player),
          mixerSourceProvider.overrideWithValue(_NoWaveforms()),
        ],
        child: MaterialApp(
          home: Scaffold(
            body: SingleChildScrollView(
              child: StemBoard(
                recordingId: 1,
                durationMs: 60000,
                stems: stems,
                connected: true,
                state: PlayerState(
                  recordingId: 1,
                  running: false,
                  speed: 1,
                  tuningHz: 440,
                  keyShiftSemitones: 0,
                  volumePercent: 50,
                  stemsEnabled: enabled,
                  stemChannels: const [
                    StemChannel(),
                    StemChannel(muted: true, audible: false),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.pump(const Duration(milliseconds: 200));
    return player;
  }

  testWidgets('one lane per stem and one playhead through all', (tester) async {
    await show(tester, enabled: true);
    expect(find.byType(StemControls), findsNWidgets(2));
    expect(find.byType(Playhead), findsOneWidget);
    expect(find.text('drums'), findsOneWidget);
    expect(find.textContaining('bass · '), findsOneWidget);
  });

  testWidgets('solo and mute become commands', (tester) async {
    final player = await show(tester, enabled: true);
    await tester.tap(find.text('S').first);
    await tester.tap(find.text('M').last);
    expect(player.calls, ['stemSolo 0 true', 'stemMuted 1 false']);
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('without the stem mix the controls take no input', (
    tester,
  ) async {
    final player = await show(tester, enabled: false);
    await tester.tap(find.text('S').first);
    expect(player.calls, isEmpty);
    expect(find.text('bass'), findsOneWidget);
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('on a phone the controls stand above their waveform and take '
      'taps', (tester) async {
    final player = await show(tester, enabled: true, width: 390);
    final controls = tester.getRect(find.byType(StemControls).first);
    final waveform = tester.getRect(find.byType(WaveformRenderer).first);
    expect(controls.bottom, lessThanOrEqualTo(waveform.top + 1));
    expect(waveform.width, greaterThan(300));
    await tester.tap(find.text('S').first);
    expect(player.calls, ['stemSolo 0 true']);
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('each lane sets the volume of its stem', (tester) async {
    for (final width in [1200.0, 390.0]) {
      final player = await show(tester, enabled: true, width: width);
      expect(find.byType(Slider), findsNWidgets(2));
      await tester.drag(find.byType(Slider).last, const Offset(-60, 0));
      await tester.pump(const Duration(milliseconds: 100));
      expect(player.calls.last, startsWith('stemVolume 1 '));
      await tester.pumpWidget(const SizedBox());
    }
  });

  testWidgets('splitting is offered until there are stems, no deleting', (
    tester,
  ) async {
    Future<void> bar({
      ValueChanged<SplitModel>? split,
      VoidCallback? regions,
    }) => tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: StemActionsBar(
            onSplit: split,
            splitModels: const {'demucs4', 'sw6'},
            onCreateRegions: regions,
          ),
        ),
      ),
    );
    final asked = <SplitModel>[];
    await bar(split: asked.add);
    expect(find.text('Aufteilen'), findsOneWidget);
    await tester.tap(find.text('Aufteilen'));
    await tester.pumpAndSettle();
    await tester.tap(find.textContaining('BS-RoFormer: 6 Spuren'));
    await tester.pumpAndSettle();
    expect(asked, [SplitModel.sw6]);
    expect(find.text('Regionen erstellen'), findsNothing);
    await bar(regions: () {});
    expect(find.text('Aufteilen'), findsNothing);
    expect(find.text('Regionen erstellen'), findsOneWidget);
    expect(find.text('Löschen'), findsNothing);
  });

  testWidgets('sets can be chosen and deleted; their models are not offered', (
    tester,
  ) async {
    final chosen = <String>[];
    var deleted = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Column(
            children: [
              StemSetPicker(
                sets: const ['bs4', 'imported'],
                selected: 'bs4',
                onSelect: chosen.add,
                onDelete: () => deleted++,
              ),
              SplitMenuButton(
                onSplit: (_) {},
                available: const {'demucs4', 'bs4'},
                existing: const {'bs4'},
              ),
            ],
          ),
        ),
      ),
    );
    await tester.tap(find.textContaining('BS-RoFormer: 4'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Importiert').last);
    await tester.pumpAndSettle();
    await tester.tap(find.byIcon(Icons.delete_outline));
    expect(chosen, ['imported']);
    expect(deleted, 1);

    await tester.tap(find.text('Aufteilen'));
    await tester.pumpAndSettle();
    final entry = tester.widget<MenuItemButton>(
      find.widgetWithText(MenuItemButton, 'BS-RoFormer: 4 Spuren'),
    );
    expect(entry.onPressed, isNull);
  });

  testWidgets('only models that can be split with are offered', (tester) async {
    Future<void> button(Set<String> available) => tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: SplitMenuButton(onSplit: (_) {}, available: available),
        ),
      ),
    );
    await button(const {'demucs6'});
    await tester.tap(find.text('Aufteilen'));
    await tester.pumpAndSettle();
    expect(find.byType(MenuItemButton), findsOneWidget);
    expect(find.textContaining('Demucs: 6 Spuren'), findsOneWidget);

    await tester.pumpWidget(const SizedBox());
    await button(const {});
    await tester.tap(find.text('Aufteilen'), warnIfMissed: false);
    await tester.pumpAndSettle();
    expect(find.byType(MenuItemButton), findsNothing);
  });

  testWidgets('fits a phone', (tester) async {
    await show(tester, enabled: true, width: 360);
    expect(tester.takeException(), isNull);
    await tester.pumpWidget(const SizedBox());
  });
}
