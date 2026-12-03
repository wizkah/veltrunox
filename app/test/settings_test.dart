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

import 'package:veltrunox_app/features/region_colors/region_color_source.dart';

import 'fake_region_color_source.dart';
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
    RegionColorSource? colors,
  }) async {
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          sharingSourceProvider.overrideWithValue(server),
          rightsProvider.overrideWithValue(rights),
          if (models != null) modelsSourceProvider.overrideWithValue(models),
          if (colors != null)
            regionColorSourceProvider.overrideWithValue(colors),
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

  testWidgets('each section is a tab; a long one scrolls and fits a phone', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(360, 500);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      MaterialApp(
        home: SettingsDialog(
          sections: [
            (
              title: 'First',
              icon: Icons.looks_one,
              content: const Column(
                children: [SizedBox(height: 900), Text('far below')],
              ),
            ),
            (
              title: 'Second',
              icon: Icons.looks_two,
              content: Builder(
                builder: (context) => TextButton(
                  onPressed: () => SettingsDialog.select(context, 'First'),
                  child: const Text('back to the first'),
                ),
              ),
            ),
          ],
        ),
      ),
    );
    expect(find.byType(Tab), findsNWidgets(2));
    await tester.scrollUntilVisible(
      find.text('far below'),
      200,
      scrollable: find
          .descendant(
            of: find.byType(SingleChildScrollView),
            matching: find.byType(Scrollable),
          )
          .first,
    );
    expect(tester.takeException(), isNull);

    await tester.tap(find.text('Second'));
    await tester.pumpAndSettle();
    expect(find.text('far below'), findsNothing);

    // A section can turn to another one.
    await tester.tap(find.text('back to the first'));
    await tester.pumpAndSettle();
    expect(find.text('back to the first'), findsNothing);
  });

  testWidgets('a single section is named by its tab', (tester) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: SettingsDialog(
          sections: [
            (title: 'Only', icon: Icons.looks_one, content: Text('content')),
          ],
        ),
      ),
    );
    expect(find.widgetWithText(Tab, 'Only'), findsOneWidget);
    expect(find.text('content'), findsOneWidget);
  });

  testWidgets('the admin finds the users and the colours of regions as tabs', (
    tester,
  ) async {
    await pump(
      tester,
      rights: const Rights(
        role: UserRole.admin,
        canManageUsers: true,
        canManageRecordings: true,
      ),
      colors: FakeRegionColorSource(),
    );
    await tester.tap(find.byIcon(Icons.settings_outlined));
    await tester.pumpAndSettle();
    expect(find.widgetWithText(Tab, 'Benutzer'), findsOneWidget);
    expect(find.widgetWithText(Tab, 'Regionen'), findsOneWidget);
    // Ends the reading of the users at a steady pace.
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('a user who manages recordings finds only the colours', (
    tester,
  ) async {
    await pump(
      tester,
      rights: const Rights(role: UserRole.user, canManageRecordings: true),
      colors: FakeRegionColorSource(),
    );
    await tester.tap(find.byIcon(Icons.settings_outlined));
    await tester.pumpAndSettle();
    expect(find.byType(Tab), findsOneWidget);
    expect(find.text('Begriff hinzufügen'), findsOneWidget);
    expect(find.text('Benutzer'), findsNothing);
  });
}
