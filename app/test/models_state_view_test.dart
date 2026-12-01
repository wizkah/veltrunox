import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/features/models/model_models.dart';
import 'package:veltrunox_app/features/models/models_controller.dart';
import 'package:veltrunox_app/features/models/models_source.dart';
import 'package:veltrunox_app/features/models/models_state_view.dart';
import 'package:veltrunox_app/features/models/models_texts.dart';
import 'package:veltrunox_app/features/server_sharing/sharing_models.dart';
import 'package:veltrunox_app/features/server_sharing/sharing_texts.dart';
import 'package:veltrunox_app/shared_ui/app_language.dart';

/// Answers the list as told: with a list, with a failure, or never.
class _Source implements ModelsSource {
  _Source(this.reading);

  Future<ModelList> Function() reading;

  @override
  Future<ModelList> list() => reading();

  @override
  Future<void> download(String id) async {}

  @override
  Future<void> cancel(String id) async {}

  @override
  Future<void> delete(String id) async {}

  @override
  Future<void> useGraphicsCard(bool enabled) async {}
}

void main() {
  tearDown(() => AppLanguage.current = AppLanguage.de);

  Future<void> show(WidgetTester tester, _Source source) async {
    await tester.pumpWidget(
      ProviderScope(
        overrides: [modelsSourceProvider.overrideWithValue(source)],
        child: MaterialApp(
          home: Scaffold(
            body: ModelsStateView(
              builder: (list) => Text('models: ${list.models.length}'),
            ),
          ),
        ),
      ),
    );
  }

  testWidgets('it shows the list once it is read', (tester) async {
    await show(
      tester,
      _Source(
        () async => const ModelList(
          available: true,
          models: [
            AnalysisModel(
              id: 'bs4',
              bytes: 10,
              source: 'https://example.org/bs4',
              terms: 'mit',
              state: ModelInstalled(),
            ),
          ],
          graphicsCard: GraphicsCard(enabled: true, ready: false),
        ),
      ),
    );
    await tester.pump();

    expect(find.text('models: 1'), findsOneWidget);
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('it says so while the list is read', (tester) async {
    await show(
      tester,
      _Source(
        () => Future<ModelList>.delayed(
          const Duration(days: 1),
          () => throw StateError('never'),
        ),
      ),
    );

    expect(find.text(ModelsTexts.loading), findsOneWidget);
    await tester.pumpWidget(const SizedBox());
    await tester.pump(const Duration(days: 2));
  });

  testWidgets('it offers to read again when that failed', (tester) async {
    var reads = 0;
    await show(
      tester,
      _Source(() async {
        reads++;
        throw StateError('no server');
      }),
    );
    await tester.pump();

    expect(find.text(ModelsTexts.failure), findsOneWidget);

    await tester.tap(find.text(ModelsTexts.retry));
    await tester.pump();

    expect(reads, greaterThan(1));
    await tester.pumpWidget(const SizedBox());
  });

  for (final language in AppLanguage.values) {
    test('the texts of the server settings are filled (${language.code})', () {
      AppLanguage.current = language;
      final texts = [
        SharingTexts.title,
        SharingTexts.loading,
        SharingTexts.failure,
        SharingTexts.enable,
        SharingTexts.enableHint,
        SharingTexts.port,
        SharingTexts.portInvalid,
        SharingTexts.https,
        SharingTexts.httpsHint,
        SharingTexts.apply,
        SharingTexts.addresses,
        SharingTexts.noWebApp,
        SharingTexts.manageUsers,
        SharingTexts.problem(const NoAccessYet()),
        SharingTexts.problem(const PortInUse()),
        SharingTexts.problem(const SharingFailed('no room')),
      ];

      for (final text in texts) {
        expect(text.trim(), isNotEmpty);
      }
      expect(
        SharingTexts.problem(const SharingFailed('no room')),
        contains('no room'),
      );
    });
  }
}
