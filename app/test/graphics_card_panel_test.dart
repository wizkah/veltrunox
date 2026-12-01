import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/features/models/graphics_card_panel.dart';
import 'package:veltrunox_app/features/models/model_models.dart';
import 'package:veltrunox_app/features/models/models_source.dart';

/// A machine with a card, with or without its libraries.
class _Card implements ModelsSource {
  _Card({required this.ready});

  final bool ready;
  bool enabled = true;
  final calls = <String>[];

  @override
  Future<ModelList> list() async => ModelList(
    available: true,
    graphicsCard: GraphicsCard(enabled: enabled, ready: ready),
    models: [
      AnalysisModel(
        id: graphicsCardLibraries,
        bytes: 1327417599,
        source: 'https://files.pythonhosted.org/packages',
        terms: 'nvidia',
        state: ready ? const ModelInstalled() : const ModelNotInstalled(),
      ),
    ],
  );

  @override
  Future<void> useGraphicsCard(bool value) async {
    enabled = value;
    calls.add('card $value');
  }

  @override
  Future<void> download(String id) async => calls.add('download $id');

  @override
  Future<void> cancel(String id) async {}

  @override
  Future<void> delete(String id) async {}
}

void main() {
  Future<void> open(WidgetTester tester, ModelsSource source) async {
    await tester.pumpWidget(
      ProviderScope(
        overrides: [modelsSourceProvider.overrideWithValue(source)],
        child: const MaterialApp(
          home: Scaffold(
            body: SingleChildScrollView(child: GraphicsCardPanel()),
          ),
        ),
      ),
    );
    await tester.pump();
  }

  testWidgets('the switch leaves the card alone and takes it again', (
    tester,
  ) async {
    final source = _Card(ready: true);
    await open(tester, source);
    expect(tester.widget<Switch>(find.byType(Switch)).value, isTrue);

    await tester.tap(find.byType(Switch));
    await tester.pump();
    await tester.pump();
    expect(source.calls, ['card false']);
    expect(tester.widget<Switch>(find.byType(Switch)).value, isFalse);
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('without the libraries the switch is off and says what to do, '
      'and they are asked for before the download', (tester) async {
    final source = _Card(ready: false);
    await open(tester, source);
    final toggle = tester.widget<Switch>(find.byType(Switch));
    expect(toggle.value, isFalse);
    expect(toggle.onChanged, isNull);
    expect(
      find.textContaining('zuerst die NVIDIA-Bibliotheken'),
      findsOneWidget,
    );
    expect(find.text('NVIDIA-Bibliotheken · 1327,4 MB'), findsOneWidget);

    await tester.tap(find.text('Herunterladen'));
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('NVIDIAs eigene Lizenz'), findsWidgets);
    await tester.tap(find.text('Herunterladen').last);
    await tester.pump(const Duration(milliseconds: 300));
    expect(source.calls, ['download cuda']);
    await tester.pumpWidget(const SizedBox());
  });
}
