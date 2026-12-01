import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/features/models/model_models.dart';
import 'package:veltrunox_app/features/models/models_controller.dart';
import 'package:veltrunox_app/features/models/models_panel.dart';
import 'package:veltrunox_app/features/models/models_source.dart';
import 'package:veltrunox_app/shared_ui/server_reason.dart';

/// Holds one model and records what is asked about it.
class _FakeModels implements ModelsSource {
  ModelState state = const ModelNotInstalled();
  String? refusal;
  final calls = <String>[];

  @override
  Future<ModelList> list() async => ModelList(
    available: true,
    models: [
      AnalysisModel(
        id: 'demucs4',
        bytes: 84141911,
        source: 'https://example.org/weights.th',
        terms: 'research_only',
        state: state,
      ),
    ],
  );

  Future<void> _ask(String call) async {
    calls.add(call);
    final code = refusal;
    if (code != null) throw ModelsFailure(ServerReason(code));
  }

  @override
  Future<void> download(String id) => _ask('download $id');

  @override
  Future<void> cancel(String id) => _ask('cancel $id');

  @override
  Future<void> delete(String id) => _ask('delete $id');

  @override
  Future<void> useGraphicsCard(bool enabled) => _ask('card $enabled');
}

void main() {
  Future<void> open(WidgetTester tester, _FakeModels source) async {
    await tester.pumpWidget(
      ProviderScope(
        overrides: [modelsSourceProvider.overrideWithValue(source)],
        child: MaterialApp(
          home: Scaffold(
            body: SingleChildScrollView(
              child: ModelsPanel(nameOf: (id) => 'Model $id'),
            ),
          ),
        ),
      ),
    );
    await tester.pump();
  }

  /// Takes the panel down, which ends the reading at a steady pace.
  Future<void> close(WidgetTester tester) =>
      tester.pumpWidget(const SizedBox());

  testWidgets('size, source and terms are shown, and asked again before the '
      'download', (tester) async {
    final source = _FakeModels();
    await open(tester, source);
    expect(find.text('Model demucs4 · 84,1 MB'), findsOneWidget);
    expect(find.textContaining('example.org'), findsOneWidget);
    expect(find.textContaining('wissenschaftliche Zwecke'), findsOneWidget);
    expect(find.text('Nicht installiert'), findsOneWidget);

    await tester.tap(find.text('Herunterladen'));
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.textContaining('Sache des Betreibers'), findsOneWidget);
    await tester.tap(find.text('Abbrechen'));
    await tester.pump(const Duration(milliseconds: 300));
    expect(source.calls, isEmpty);

    await tester.tap(find.text('Herunterladen'));
    await tester.pump(const Duration(milliseconds: 300));
    await tester.tap(find.text('Herunterladen').last);
    await tester.pump(const Duration(milliseconds: 300));
    expect(source.calls, ['download demucs4']);
    await close(tester);
  });

  testWidgets('a running download shows how far it is and can be cancelled', (
    tester,
  ) async {
    final source = _FakeModels()..state = const ModelDownloading(21000000);
    await open(tester, source);
    expect(find.textContaining('21,0 MB von 84,1 MB'), findsOneWidget);

    await tester.tap(find.text('Abbrechen'));
    await tester.pump();
    expect(source.calls, ['cancel demucs4']);

    // The list is read again on its own.
    source.state = const ModelInstalled();
    await tester.pump(ModelsController.pace);
    await tester.pump();
    expect(find.text('Installiert'), findsOneWidget);
    await close(tester);
  });

  testWidgets('deleting asks first; a refusal is said in words', (
    tester,
  ) async {
    final source = _FakeModels()
      ..state = const ModelInstalled()
      ..refusal = 'model_in_use';
    await open(tester, source);

    await tester.tap(find.text('Löschen'));
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.text('„Model demucs4“ löschen?'), findsOneWidget);
    await tester.tap(find.text('Löschen').last);
    await tester.pump(const Duration(milliseconds: 300));
    await tester.pump(const Duration(milliseconds: 300));

    expect(source.calls, ['delete demucs4']);
    expect(find.textContaining('braucht das Modell'), findsOneWidget);
    await close(tester);
  });

  testWidgets('a failed download is named and can be tried again', (
    tester,
  ) async {
    final source = _FakeModels()
      ..state = const ModelFailed('model_checksum_wrong');
    await open(tester, source);
    expect(find.textContaining('nicht die erwartete Datei'), findsOneWidget);
    expect(find.text('Herunterladen'), findsOneWidget);
    await close(tester);
  });

  testWidgets('fits a phone', (tester) async {
    tester.view.physicalSize = const Size(360, 700);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await open(tester, _FakeModels());
    expect(tester.takeException(), isNull);
    await close(tester);
  });
}
