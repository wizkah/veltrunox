import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/features/server_sharing/address_qr.dart';
import 'package:veltrunox_app/features/server_sharing/server_indicator.dart';
import 'package:veltrunox_app/features/server_sharing/sharing_controller.dart';
import 'package:veltrunox_app/features/server_sharing/sharing_panel.dart';
import 'package:veltrunox_app/features/server_sharing/sharing_models.dart';
import 'package:veltrunox_app/features/server_sharing/sharing_source.dart';
import 'package:veltrunox_app/features/server_sharing/sharing_texts.dart';

class FakeSharingSource implements SharingSource {
  SharingStatus current = const SharingStatus(
    settings: SharingSettings(enabled: false, port: 8080, https: false),
  );
  SharingProblem? refusal;
  final applied = <SharingSettings>[];

  @override
  Future<SharingStatus> status() async => current;

  @override
  Future<SharingStatus> apply(SharingSettings settings) async {
    applied.add(settings);
    final problem = refusal;
    return current = SharingStatus(
      settings: SharingSettings(
        enabled: settings.enabled && problem == null,
        port: settings.port,
        https: settings.https,
      ),
      addresses: settings.enabled && problem == null
          ? ['http://mac.local:${settings.port}']
          : const [],
      problem: problem,
    );
  }
}

Future<void> pump(
  WidgetTester tester,
  Widget child, {
  SharingSource? source,
}) async {
  await tester.pumpWidget(
    ProviderScope(
      overrides: [sharingSourceProvider.overrideWithValue(source)],
      child: MaterialApp(home: Scaffold(body: child)),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('switching on uses the entered port and shows the address', (
    tester,
  ) async {
    final source = FakeSharingSource();
    await pump(tester, SharingPanel(onManageUsers: () {}), source: source);

    await tester.enterText(find.byType(TextField), '9000');
    await tester.pump();
    await tester.tap(find.text(SharingTexts.enable));
    await tester.pumpAndSettle();

    expect(source.applied.single.enabled, isTrue);
    expect(source.applied.single.port, 9000);
    expect(find.text('http://mac.local:9000'), findsOneWidget);
  });

  testWidgets('a port out of range cannot be applied', (tester) async {
    final source = FakeSharingSource();
    await pump(tester, SharingPanel(onManageUsers: () {}), source: source);

    await tester.enterText(find.byType(TextField), '80');
    await tester.pump();
    await tester.tap(find.text(SharingTexts.enable));
    await tester.pumpAndSettle();

    expect(find.text(SharingTexts.portInvalid), findsOneWidget);
    expect(source.applied, isEmpty);
  });

  testWidgets('without a way in the settings lead to users and guest access', (
    tester,
  ) async {
    var asked = false;
    final source = FakeSharingSource()..refusal = const NoAccessYet();
    await pump(
      tester,
      SharingPanel(onManageUsers: () => asked = true),
      source: source,
    );

    await tester.tap(find.text(SharingTexts.enable));
    await tester.pumpAndSettle();
    await tester.tap(find.text(SharingTexts.manageUsers));

    expect(asked, isTrue);
  });

  testWidgets('an address is shown as a QR code with the turtle on a click', (
    tester,
  ) async {
    final source = FakeSharingSource();
    await pump(tester, SharingPanel(onManageUsers: () {}), source: source);
    await tester.tap(find.text(SharingTexts.enable));
    await tester.pumpAndSettle();

    await tester.tap(find.text('http://mac.local:8080'));
    await tester.pumpAndSettle();

    expect(find.text(SharingTexts.scanTitle), findsOneWidget);
    expect(find.byType(AddressQr), findsOneWidget);
    expect(find.byType(Image), findsOneWidget);
  });

  testWidgets('the top bar says whether the server runs and shows where', (
    tester,
  ) async {
    final source = FakeSharingSource();
    await pump(tester, const ServerIndicator(), source: source);
    expect(find.text(SharingTexts.stopped), findsOneWidget);
    await tester.tap(find.text(SharingTexts.stopped));
    await tester.pumpAndSettle();
    expect(find.text(SharingTexts.stoppedHint), findsOneWidget);
    await tester.tap(find.text(SharingTexts.close));
    await tester.pumpAndSettle();

    source.current = const SharingStatus(
      settings: SharingSettings(enabled: true, port: 8080, https: false),
      addresses: ['http://mac.local:8080', 'http://192.168.1.2:8080'],
    );
    // A new start reads the status again.
    await tester.pumpWidget(const SizedBox());
    await pump(tester, const ServerIndicator(), source: source);
    expect(find.text(SharingTexts.running), findsOneWidget);
    await tester.tap(find.text(SharingTexts.running));
    await tester.pumpAndSettle();
    expect(find.text('http://mac.local:8080'), findsOneWidget);

    await tester.tap(find.byTooltip(SharingTexts.nextAddress));
    await tester.pumpAndSettle();
    expect(find.text('http://192.168.1.2:8080'), findsOneWidget);
  });
}
