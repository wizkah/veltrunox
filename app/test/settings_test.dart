import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/composition/settings_dialog.dart';
import 'package:veltrunox_app/composition/settings_entry.dart';
import 'package:veltrunox_app/features/access/access_controller.dart';
import 'package:veltrunox_app/features/access/access_models.dart';
import 'package:veltrunox_app/features/models/model_models.dart';
import 'package:veltrunox_app/features/models/models_source.dart';
import 'package:veltrunox_app/features/server_sharing/sharing_controller.dart';
import 'package:veltrunox_app/features/server_sharing/sharing_source.dart';

import 'server_sharing_test.dart' show FakeSharingSource;

/// A server that can download models and has none to show.
class _Models implements ModelsSource {
  @override
  Future<ModelList> list() async =>
      const ModelList(available: true, models: []);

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
  Future<void> pump(
    WidgetTester tester, {
    SharingSource? server,
    Rights? rights,
    ModelsSource? models,
  }) async {
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          sharingSourceProvider.overrideWithValue(server),
          rightsProvider.overrideWithValue(rights),
          if (models != null) modelsSourceProvider.overrideWithValue(models),
        ],
        child: const MaterialApp(home: Scaffold(body: SettingsEntry())),
      ),
    );
    await tester.pumpAndSettle();
  }

  testWidgets('nothing to set, no settings', (tester) async {
    await pump(tester);
    expect(find.byIcon(Icons.settings_outlined), findsNothing);
  });

  testWidgets('the server of the application is set in the settings', (
    tester,
  ) async {
    await pump(tester, server: FakeSharingSource());
    await tester.tap(find.byIcon(Icons.settings_outlined));
    await tester.pumpAndSettle();
    expect(find.text('Einstellungen'), findsOneWidget);
    expect(find.text('Server im Netzwerk'), findsOneWidget);
    // Nobody who may manage models is signed in.
    expect(find.text('Modelle'), findsNothing);
  });

  testWidgets('the admin finds the models in the settings, also in a browser', (
    tester,
  ) async {
    await pump(
      tester,
      rights: const Rights(role: UserRole.admin, canManageModels: true),
      models: _Models(),
    );
    await tester.tap(find.byIcon(Icons.settings_outlined));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 300));
    expect(find.text('Modelle'), findsOneWidget);
    expect(find.text('Server im Netzwerk'), findsNothing);
    // Ends the reading at a steady pace.
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('sections stand one below the other and fit a phone', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(360, 500);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      const MaterialApp(
        home: SettingsDialog(
          sections: [
            (title: 'First', content: SizedBox(height: 400)),
            (title: 'Second', content: Text('below')),
          ],
        ),
      ),
    );
    expect(find.text('First'), findsOneWidget);
    await tester.scrollUntilVisible(find.text('below'), 100);
    expect(tester.takeException(), isNull);
  });
}
