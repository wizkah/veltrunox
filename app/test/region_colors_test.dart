import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/design/theme/app_theme.dart';
import 'package:veltrunox_app/features/region_colors/region_color_source.dart';
import 'package:veltrunox_app/features/region_colors/region_colors_panel.dart';
import 'package:veltrunox_app/features/region_colors/region_palette.dart';

import 'fake_region_color_source.dart';

const _green = Color(0xFF34D399);
const _pink = Color(0xFFF472B6);

Future<FakeRegionColorSource> _open(
  WidgetTester tester, [
  FakeRegionColorSource? given,
]) async {
  tester.view.physicalSize = const Size(900, 1200);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final source = given ?? FakeRegionColorSource();
  await tester.pumpWidget(
    ProviderScope(
      overrides: [regionColorSourceProvider.overrideWithValue(source)],
      child: MaterialApp(
        theme: buildAppTheme(),
        home: const Scaffold(
          body: SingleChildScrollView(child: RegionColorsPanel()),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
  return source;
}

Finder _term(int index) => find.byType(TextField).at(index);

Future<void> _save(WidgetTester tester) async {
  await tester.tap(find.widgetWithText(FilledButton, 'Speichern'));
  await tester.pumpAndSettle();
}

void main() {
  group('the palette', () {
    const palette = RegionPalette([
      RegionColorTerm(term: 'Verse', color: _green),
      RegionColorTerm(term: 'Chorus', color: _pink),
    ]);

    test('takes the first term a name starts with, ignoring case', () {
      expect(palette.colorOf('Verse 2'), _green);
      expect(palette.colorOf('  chorus'), _pink);
      expect(palette.colorOf('Verse-B'), _green);
    });

    test('does not match a longer word or nothing at all', () {
      expect(palette.colorOf('Versus'), isNull);
      expect(palette.colorOf('Bridge'), isNull);
    });
  });

  testWidgets('a changed term is stored only on "Save"', (tester) async {
    final source = await _open(tester);
    FilledButton save() =>
        tester.widget(find.widgetWithText(FilledButton, 'Speichern'));
    expect(save().onPressed, isNull);

    await tester.enterText(_term(0), 'Strophe');
    await tester.pump();
    expect(save().onPressed, isNotNull);
    expect(source.saved, isEmpty);

    await _save(tester);
    expect(source.saved.single, const [
      RegionColorTerm(term: 'Strophe', color: _green),
      RegionColorTerm(term: 'Chorus', color: _pink),
    ]);
    expect(find.text('Farben gespeichert.'), findsOneWidget);
  });

  testWidgets('an empty or repeated term is refused at its field', (
    tester,
  ) async {
    final source = await _open(tester);

    await tester.enterText(_term(1), 'verse');
    await tester.pump();
    await _save(tester);
    expect(find.text('Diesen Begriff gibt es schon.'), findsOneWidget);

    await tester.enterText(_term(1), ' ');
    await tester.pump();
    await _save(tester);
    expect(find.text('Bitte ausfüllen.'), findsOneWidget);
    expect(source.saved, isEmpty);
  });

  testWidgets('terms are added, moved and removed; the order is kept', (
    tester,
  ) async {
    final source = await _open(tester);

    await tester.tap(find.text('Begriff hinzufügen'));
    await tester.pump();
    await tester.enterText(_term(2), 'Solo');
    await tester.tap(find.byTooltip('Nach oben').at(2));
    await tester.pump();
    await tester.tap(find.byTooltip('Begriff entfernen').first);
    await tester.pump();
    await _save(tester);

    expect(source.saved.single.map((entry) => entry.term), ['Solo', 'Chorus']);
  });

  testWidgets('a colour is chosen by its hex value', (tester) async {
    final source = await _open(tester);

    await tester.tap(find.byTooltip('Farbe wählen: #34D399'));
    await tester.pumpAndSettle();
    await tester.enterText(find.widgetWithText(TextField, 'Hex-Wert'), '#12');
    await tester.pump();
    expect(find.text('Sechs Hex-Ziffern, etwa #34D399.'), findsOneWidget);
    await tester.enterText(
      find.widgetWithText(TextField, 'Hex-Wert'),
      '#123456',
    );
    await tester.pump();
    await tester.tap(find.widgetWithText(FilledButton, 'Übernehmen'));
    await tester.pumpAndSettle();
    await _save(tester);

    expect(source.saved.single.first.color, const Color(0xFF123456));
  });

  testWidgets('"Discard" goes back to the stored list', (tester) async {
    final source = await _open(tester);

    await tester.enterText(_term(0), 'Strophe');
    await tester.pump();
    await tester.tap(find.widgetWithText(OutlinedButton, 'Verwerfen'));
    await tester.pump();

    expect(find.text('Verse'), findsOneWidget);
    expect(source.saved, isEmpty);
  });

  testWidgets('a change by somebody else reaches an untouched list', (
    tester,
  ) async {
    final source = await _open(tester);

    source.changeElsewhere(const [
      RegionColorTerm(term: 'Intro', color: _green),
    ]);
    await tester.pumpAndSettle();

    expect(find.text('Intro'), findsOneWidget);
    expect(find.text('Chorus'), findsNothing);
  });

  testWidgets('a refusal by the server says so', (tester) async {
    final source = FakeRegionColorSource()..refusal = 'not allowed';
    await _open(tester, source);

    await tester.enterText(_term(0), 'Strophe');
    await tester.pump();
    await _save(tester);

    expect(
      find.text('Die Farben wurden nicht gespeichert: not allowed'),
      findsOneWidget,
    );
  });
}
