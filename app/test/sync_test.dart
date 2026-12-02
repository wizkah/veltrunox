import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/composition/settings_entry.dart';
import 'package:veltrunox_app/design/theme/app_theme.dart';
import 'package:veltrunox_app/features/access/access_controller.dart';
import 'package:veltrunox_app/features/access/access_models.dart';
import 'package:veltrunox_app/features/server_sharing/sharing_controller.dart';
import 'package:veltrunox_app/features/sync/sync_controller.dart';
import 'package:veltrunox_app/features/sync/sync_models.dart';
import 'package:veltrunox_app/features/sync/sync_section.dart';
import 'package:veltrunox_app/features/sync/sync_source.dart';
import 'package:veltrunox_app/shared_ui/server_reason.dart';

import 'fake_sync_source.dart';

const _pi = SyncPeer(name: 'Proberaum-Pi', url: 'https://pinsplayer.local');

const _conflict = SyncConflict(
  kind: ConflictKind.label,
  uid: 'label-1',
  local: 'Hier at 100 ms',
  remote: 'Dort at 100 ms',
);

SyncPreview _preview({
  bool firstSync = false,
  int removalsOnPeer = 0,
  bool clockLarge = false,
  List<PreviewEntry> entries = const [],
  int undecided = 0,
}) => SyncPreview(
  peerName: 'Pi',
  firstSync: firstSync,
  clockOffsetMs: clockLarge ? 3_600_000 : 0,
  clockLarge: clockLarge,
  unchanged: 1,
  removalsHere: 0,
  removalsOnPeer: removalsOnPeer,
  undecided: undecided,
  entries: entries,
);

Future<void> _open(WidgetTester tester, FakeSyncSource source) async {
  tester.view.physicalSize = const Size(900, 1600);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [syncSourceProvider.overrideWithValue(source)],
      child: MaterialApp(
        theme: buildAppTheme(),
        home: const Scaffold(body: SingleChildScrollView(child: SyncSection())),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('without another server it offers to set one up, and checks the '
      'form before it asks', (tester) async {
    final source = FakeSyncSource();
    await _open(tester, source);
    expect(find.text('Noch kein anderer Server eingerichtet.'), findsOneWidget);
    expect(find.text('Vergleichen'), findsNothing);

    await tester.tap(find.text('Einrichten'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Prüfen und speichern'));
    await tester.pumpAndSettle();
    expect(find.text('Bitte ausfüllen'), findsNWidgets(3));
    expect(source.calls.where((call) => call.startsWith('setPeer')), isEmpty);

    // The other server refuses the token: the dialog stays and says why.
    source.failure = const ServerReason('peer_sign_in_refused');
    await tester.enterText(find.widgetWithText(TextField, 'Name'), 'Pi');
    await tester.enterText(
      find.widgetWithText(TextField, 'Adresse'),
      'https://pi.local',
    );
    await tester.enterText(find.widgetWithText(TextField, 'Token'), 'vxt_x');
    await tester.tap(find.text('Prüfen und speichern'));
    await tester.pumpAndSettle();
    expect(
      find.text(
        'Der andere Server lehnt den Zugang ab; vielleicht wurde er dort '
        'widerrufen. Erneut koppeln.',
      ),
      findsOneWidget,
    );
    expect(find.text('Anderer Server'), findsOneWidget);

    await tester.tap(find.text('Prüfen und speichern'));
    await tester.pumpAndSettle();
    expect(source.calls, contains('setPeer Pi https://pi.local false'));
    expect(find.text('Anderer Server'), findsNothing);
    expect(find.text('Pi'), findsOneWidget);
    expect(find.text('Vergleichen'), findsOneWidget);
  });

  testWidgets('the peer is removed only after a confirmation', (tester) async {
    final source = FakeSyncSource(peerNow: _pi);
    await _open(tester, source);
    await tester.tap(find.text('Entfernen'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Abbrechen'));
    await tester.pumpAndSettle();
    expect(source.calls, isNot(contains('clearPeer')));

    await tester.tap(find.text('Entfernen'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Entfernen'));
    await tester.pumpAndSettle();
    expect(source.calls, contains('clearPeer'));
    expect(find.text('Noch kein anderer Server eingerichtet.'), findsOneWidget);
  });

  testWidgets('the preview names a first sync, removals and clocks before '
      'anything is applied', (tester) async {
    final source = FakeSyncSource(
      peerNow: _pi,
      preview: _preview(
        firstSync: true,
        removalsOnPeer: 1,
        clockLarge: true,
        entries: const [
          PreviewEntry(
            hash: 'a',
            title: 'Neu hier',
            kind: PreviewKind.fromPeer,
          ),
          PreviewEntry(
            hash: 'b',
            title: 'Weg dort',
            kind: PreviewKind.removedOnPeer,
          ),
        ],
      ),
    );
    await _open(tester, source);
    await tester.tap(find.text('Vergleichen'));
    await tester.pumpAndSettle();

    expect(find.text('Vorschau des Abgleichs'), findsOneWidget);
    expect(find.textContaining('erste Abgleich'), findsOneWidget);
    expect(
      find.text('Entfernt werden Aufnahmen: 1 auf dem anderen Server.'),
      findsOneWidget,
    );
    expect(find.textContaining('gehen um 3600 s auseinander'), findsOneWidget);
    expect(find.text('Neu für diesen Server'), findsOneWidget);
    expect(find.text('Wird auf dem anderen Server entfernt'), findsOneWidget);
    expect(find.text('1 Aufnahmen sind unverändert.'), findsOneWidget);
    expect(source.calls, isNot(contains('start')));
    await tester.tap(find.byTooltip('Schließen').last);
    await tester.pumpAndSettle();
  });

  testWidgets(
    'an open conflict blocks "Apply" until it is decided or left as it '
    'is',
    (tester) async {
      final source = FakeSyncSource(
        peerNow: _pi,
        preview: _preview(
          undecided: 1,
          entries: const [
            PreviewEntry(
              hash: 'a',
              title: 'Song',
              kind: PreviewKind.changes,
              toPeer: 1,
              conflicts: [_conflict],
            ),
          ],
        ),
      );
      await _open(tester, source);
      await tester.tap(find.text('Vergleichen'));
      await tester.pumpAndSettle();

      expect(
        find.text('Offen: die Zeiten reichen nicht, um zu entscheiden.'),
        findsOneWidget,
      );
      expect(find.text('1 Konflikte sind noch offen.'), findsOneWidget);
      FilledButton apply() =>
          tester.widget(find.widgetWithText(FilledButton, 'Anwenden'));
      expect(apply().onPressed, isNull);

      // Left as they are, the sync may go on.
      await tester.tap(find.text('Offene Konflikte so lassen, wie sie sind'));
      await tester.pumpAndSettle();
      expect(apply().onPressed, isNotNull);
      await tester.tap(find.text('Offene Konflikte so lassen, wie sie sind'));
      await tester.pumpAndSettle();
      expect(apply().onPressed, isNull);

      // Decided, the conflict no longer blocks.
      await tester.tap(find.textContaining('Hier: Hier at 100 ms'));
      await tester.pumpAndSettle();
      expect(source.calls, contains('decide label:label-1:local'));
      expect(find.text('1 Konflikte sind noch offen.'), findsNothing);
      expect(apply().onPressed, isNotNull);
      await tester.tap(find.byTooltip('Schließen').last);
      await tester.pumpAndSettle();
    },
  );

  testWidgets('a run is followed to its report, with a failure in words', (
    tester,
  ) async {
    final source =
        FakeSyncSource(
            peerNow: _pi,
            preview: _preview(
              entries: const [
                PreviewEntry(
                  hash: 'a',
                  title: 'Eins',
                  kind: PreviewKind.toPeer,
                ),
                PreviewEntry(
                  hash: 'b',
                  title: 'Zwei',
                  kind: PreviewKind.toPeer,
                ),
              ],
            ),
          )
          ..statuses = const [
            SyncStatus(
              running: true,
              progress: SyncProgress(total: 2, done: 1, current: 'Zwei'),
            ),
            SyncStatus(
              hasLastRun: true,
              report: SyncReport(
                cancelled: false,
                completed: false,
                items: [
                  ItemReport(
                    hash: 'a',
                    title: 'Eins',
                    outcome: ItemOutcome.done,
                  ),
                  ItemReport(
                    hash: 'b',
                    title: 'Zwei',
                    outcome: ItemOutcome.failed,
                    reason: 'the peer refused',
                  ),
                ],
              ),
            ),
          ];
    await _open(tester, source);
    await tester.tap(find.text('Vergleichen'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Anwenden'));
    await tester.pump();
    await tester.pump(SyncController.pace);

    expect(find.textContaining('1 von 2 Aufnahmen'), findsOneWidget);
    expect(find.text('Gerade: Zwei'), findsOneWidget);

    await tester.pump(SyncController.pace);
    await tester.pumpAndSettle();
    expect(find.text('Ergebnis des Abgleichs'), findsOneWidget);
    expect(
      find.text(
        'Der Abgleich ist nicht vollständig. Ein neuer Lauf macht dort weiter.',
      ),
      findsOneWidget,
    );
    expect(find.text('Eins · Erledigt'), findsOneWidget);
    expect(find.text('Zwei · Fehlgeschlagen'), findsOneWidget);
    expect(find.text('the peer refused'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Schließen'));
    await tester.pumpAndSettle();
    expect(find.text('Ergebnis des Abgleichs'), findsNothing);
  });

  testWidgets('a preview that cannot be made says why and can be tried again', (
    tester,
  ) async {
    final source = FakeSyncSource(peerNow: _pi)
      ..failure = const ServerReason('peer_unreachable');
    await _open(tester, source);
    await tester.tap(find.text('Vergleichen'));
    await tester.pumpAndSettle();
    expect(
      find.text(
        'Der andere Server ist nicht erreichbar. Adresse und Netz prüfen.',
      ),
      findsOneWidget,
    );
    await tester.tap(find.text('Erneut versuchen'));
    await tester.pumpAndSettle();
    expect(find.text('Beide Bibliotheken sind gleich.'), findsOneWidget);
    await tester.tap(find.byTooltip('Schließen').last);
    await tester.pumpAndSettle();
  });

  testWidgets('servers that have synced are listed and forgotten after a '
      'confirmation', (tester) async {
    final source = FakeSyncSource(
      peerNow: _pi,
      counterparts: const [
        SyncCounterpart(instanceId: 'x', name: 'Laptop', syncedUntilMs: 0),
        SyncCounterpart(
          instanceId: 'y',
          name: 'Studio',
          syncedUntilMs: 1700000000000,
        ),
      ],
    );
    await _open(tester, source);
    expect(find.text('Laptop'), findsOneWidget);
    expect(find.text('Noch kein vollständiger Abgleich'), findsOneWidget);
    expect(find.textContaining('Letzter Abgleich'), findsOneWidget);

    await tester.tap(find.text('Vergessen').first);
    await tester.pumpAndSettle();
    expect(find.text('„Laptop“ vergessen?'), findsOneWidget);
    await tester.tap(find.widgetWithText(FilledButton, 'Vergessen'));
    await tester.pumpAndSettle();
    expect(source.calls, contains('forget x'));
    expect(find.text('Laptop'), findsNothing);
    expect(find.text('Studio'), findsOneWidget);
  });

  group('in the settings', () {
    Future<void> pump(WidgetTester tester, Rights? rights) async {
      await tester.pumpWidget(
        ProviderScope(
          overrides: [
            sharingSourceProvider.overrideWithValue(null),
            rightsProvider.overrideWithValue(rights),
            syncSourceProvider.overrideWithValue(FakeSyncSource()),
          ],
          child: const MaterialApp(home: Scaffold(body: SettingsEntry())),
        ),
      );
      await tester.pumpAndSettle();
    }

    testWidgets('only somebody who may sync finds the section', (tester) async {
      await pump(tester, const Rights(role: UserRole.user));
      expect(find.byIcon(Icons.settings_outlined), findsNothing);
    });

    testWidgets('the admin finds it', (tester) async {
      await pump(
        tester,
        const Rights(role: UserRole.admin, canSyncLibrary: true),
      );
      await tester.tap(find.byIcon(Icons.settings_outlined));
      await tester.pumpAndSettle();
      expect(find.text('Abgleich'), findsOneWidget);
      expect(
        find.text('Noch kein anderer Server eingerichtet.'),
        findsOneWidget,
      );
    });
  });
}
