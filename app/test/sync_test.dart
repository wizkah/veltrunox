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
import 'package:veltrunox_app/features/sync/sync_menu_button.dart';
import 'package:veltrunox_app/features/sync/sync_section.dart';
import 'package:veltrunox_app/features/sync/sync_source.dart';
import 'package:veltrunox_app/shared_ui/server_reason.dart';

import 'fake_sync_source.dart';

const _pi = SyncPeer(
  id: 1,
  name: 'Proberaum-Pi',
  url: 'https://pinsplayer.local',
);

const _fingerprint =
    'AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89:'
    'AB:CD:EF:01:23:45:67:89:AB:CD:EF:01:23:45:67:89';

const _studioUrl = 'https://studio.local:8443';
const _studio = ProbedServer(
  url: _studioUrl,
  instanceId: 'studio',
  name: 'Studio',
  transport: ServerTransport.untrusted,
  authorityName: 'Veltrunox local CA',
  fingerprint: _fingerprint,
);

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
  tester.view.physicalSize = const Size(900, 2000);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [syncSourceProvider.overrideWithValue(source)],
      child: MaterialApp(
        theme: buildAppTheme(),
        home: Scaffold(
          appBar: AppBar(actions: const [SyncMenuButton()]),
          body: const SingleChildScrollView(
            child: SyncSection(withPeers: true),
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

/// The entry of [name] in the sync menu of the top bar.
Finder _menuEntry(String name) =>
    find.ancestor(of: find.text(name), matching: find.byType(MenuItemButton));

/// Opens the sync menu of the top bar.
Future<void> _openMenu(WidgetTester tester) async {
  await tester.tap(find.byTooltip('Synchronisieren'));
  await tester.pumpAndSettle();
}

/// Closes the sync menu by a click beside it.
Future<void> _closeMenu(WidgetTester tester) async {
  await tester.tapAt(const Offset(450, 1900));
  await tester.pumpAndSettle();
}

/// Chooses [name] in the sync menu: starts a sync with a ready server, or
/// leads to what fixes another one; "Server hinzufügen" adds one.
Future<void> _syncWith(WidgetTester tester, String name) async {
  await _openMenu(tester);
  await tester.tap(_menuEntry(name));
  await tester.pumpAndSettle();
}

/// The buttons labelled [label], of any kind.
Finder _buttons(String label) => find.ancestor(
  of: find.text(label),
  matching: find.byWidgetPredicate((widget) => widget is ButtonStyleButton),
);

Future<void> _tapButton(WidgetTester tester, String label) async {
  final button = _buttons(label).last;
  await tester.ensureVisible(button);
  await tester.pumpAndSettle();
  await tester.tap(button);
  await tester.pumpAndSettle();
}

ButtonStyleButton _button(WidgetTester tester, String label) =>
    tester.widget(_buttons(label).last);

void main() {
  testWidgets('a found server is trusted by its fingerprint and paired by an '
      'admin sign-in; the password is not kept', (tester) async {
    final source = FakeSyncSource(
      found: const [
        FoundServer(instanceId: 'studio', name: 'Studio', url: _studioUrl),
      ],
      probes: const {_studioUrl: _studio},
    );
    await _open(tester, source);
    expect(find.text('Noch kein anderer Server gekoppelt.'), findsOneWidget);

    await _syncWith(tester, 'Server hinzufügen');
    await _tapButton(tester, 'Suchen');
    expect(source.calls, contains('search'));
    await tester.tap(find.text('Studio'));
    await tester.pumpAndSettle();

    expect(find.text('Diesem Server wird nicht vertraut'), findsOneWidget);
    expect(find.textContaining('Veltrunox local CA'), findsOneWidget);
    expect(
      find.text(
        'AB:CD:EF:01:23:45:67:89\nAB:CD:EF:01:23:45:67:89\n'
        'AB:CD:EF:01:23:45:67:89\nAB:CD:EF:01:23:45:67:89',
      ),
      findsOneWidget,
    );
    await _tapButton(tester, 'Diesem Server vertrauen');
    expect(find.text('Bei „Studio“ als Admin anmelden'), findsOneWidget);

    await _tapButton(tester, 'Koppeln');
    expect(find.text('Bitte ausfüllen'), findsNWidgets(2));
    expect(source.calls.where((call) => call.startsWith('pair')), isEmpty);

    // A refused password is named; the dialog stays and asks for it again.
    source.failure = const ServerReason('peer_password_refused');
    await tester.enterText(
      find.widgetWithText(TextField, 'Benutzername'),
      'root',
    );
    await tester.enterText(
      find.widgetWithText(TextField, 'Passwort'),
      'geheim',
    );
    await _tapButton(tester, 'Koppeln');
    expect(
      find.text(
        'Benutzername oder Passwort werden vom anderen Server abgelehnt.',
      ),
      findsOneWidget,
    );
    expect(find.text('geheim'), findsNothing);

    await tester.enterText(
      find.widgetWithText(TextField, 'Passwort'),
      'geheim',
    );
    await _tapButton(tester, 'Koppeln');
    expect(source.passwordGiven, isTrue);
    expect(source.calls, contains('pair $_studioUrl root $_fingerprint false'));
    expect(source.calls.any((call) => call.contains('geheim')), isFalse);
    expect(find.text('Bei „Studio“ als Admin anmelden'), findsNothing);
    expect(find.text('„Studio“ ist gekoppelt.'), findsOneWidget);
    expect(find.text('Studio'), findsOneWidget);
    // The settings list it without its state; the menu checks it.
    expect(find.text('Bereit'), findsNothing);
    await _openMenu(tester);
    expect(find.text('Bereit'), findsOneWidget);
  });

  testWidgets('an address typed by hand is checked; a plain connection needs a '
      'deliberate confirmation and stays marked', (tester) async {
    const plainUrl = 'http://10.0.0.5:8080';
    final source = FakeSyncSource(
      probes: const {
        plainUrl: ProbedServer(
          url: plainUrl,
          instanceId: 'plain',
          name: 'Keller',
          transport: ServerTransport.plain,
        ),
      },
    );
    await _open(tester, source);
    await _syncWith(tester, 'Server hinzufügen');

    await _tapButton(tester, 'Prüfen');
    expect(find.text('Bitte ausfüllen'), findsOneWidget);

    await tester.enterText(
      find.widgetWithText(TextField, 'Adresse'),
      'nirgends.local',
    );
    await _tapButton(tester, 'Prüfen');
    expect(
      find.text(
        'Der andere Server ist nicht erreichbar. Adresse und Netz prüfen.',
      ),
      findsOneWidget,
    );

    await tester.enterText(find.widgetWithText(TextField, 'Adresse'), plainUrl);
    await _tapButton(tester, 'Prüfen');
    expect(find.text('Die Verbindung ist unverschlüsselt'), findsOneWidget);
    expect(_button(tester, 'Unverschlüsselt koppeln').onPressed, isNull);
    await tester.tap(find.byType(Checkbox));
    await tester.pumpAndSettle();
    await _tapButton(tester, 'Unverschlüsselt koppeln');

    await tester.enterText(
      find.widgetWithText(TextField, 'Benutzername'),
      'root',
    );
    await tester.enterText(find.widgetWithText(TextField, 'Passwort'), 'x');
    await _tapButton(tester, 'Koppeln');
    expect(source.calls, contains('pair $plainUrl root null true'));
    expect(find.text('Keller'), findsOneWidget);
    expect(find.text('unverschlüsselt'), findsOneWidget);
  });

  testWidgets('the menu names the state of each peer and offers what helps; '
      'only a ready one starts a sync', (tester) async {
    const revoked = SyncPeer(
      id: 2,
      name: 'Laptop',
      url: 'https://laptop.local',
    );
    const changed = SyncPeer(id: 3, name: 'Studio', url: _studioUrl);
    const away = SyncPeer(id: 4, name: 'Bühne', url: 'https://buehne.local');
    final source =
        FakeSyncSource(
            peers: const [_pi, revoked, changed, away],
            probes: const {
              'https://laptop.local': ProbedServer(
                url: 'https://laptop.local',
                instanceId: 'laptop',
                name: 'Laptop',
                transport: ServerTransport.systemTrusted,
              ),
              _studioUrl: _studio,
            },
          )
          ..checks.addAll({
            2: const PeerCheck(PeerCondition.pairAgain),
            3: const PeerCheck(PeerCondition.certificateChanged),
            4: const PeerCheck(
              PeerCondition.unreachable,
              detail: 'connection refused',
            ),
          });
    await _open(tester, source);

    // The settings neither check the peers nor add or pair them.
    expect(find.text('Bereit'), findsNothing);
    expect(find.textContaining('Zertifikat geändert'), findsNothing);
    expect(_buttons('Server hinzufügen'), findsNothing);
    expect(_buttons('Erneut koppeln'), findsNothing);

    await _openMenu(tester);
    expect(find.text('Bereit'), findsOneWidget);
    expect(find.textContaining('Erneut koppeln: '), findsOneWidget);
    expect(find.textContaining('Zertifikat geändert'), findsOneWidget);
    expect(find.textContaining('(connection refused)'), findsOneWidget);
    final usable = [
      for (final name in ['Proberaum-Pi', 'Laptop', 'Studio', 'Bühne'])
        tester.widget<MenuItemButton>(_menuEntry(name)).onPressed != null,
    ];
    expect(usable, [true, true, true, false]);
    await _closeMenu(tester);

    // Pairing again goes straight to the sign-in where the system trusts the
    // server, and keeps the peer.
    await _syncWith(tester, 'Laptop');
    expect(find.text('Bei „Laptop“ als Admin anmelden'), findsOneWidget);
    await tester.enterText(
      find.widgetWithText(TextField, 'Benutzername'),
      'root',
    );
    await tester.enterText(find.widgetWithText(TextField, 'Passwort'), 'x');
    await _tapButton(tester, 'Koppeln');
    expect(source.calls, contains('pair https://laptop.local root null false'));
    expect(source.peersNow.where((peer) => peer.id == 2), hasLength(1));
    await _openMenu(tester);
    expect(find.textContaining('Erneut koppeln: '), findsNothing);
    await _closeMenu(tester);

    // A changed authority is accepted only after comparing, with a warning.
    await _syncWith(tester, 'Studio');
    expect(
      find.text('Die Zertifizierungsstelle hat sich geändert'),
      findsOneWidget,
    );
    expect(find.textContaining('anderer Server sein'), findsOneWidget);
    await _tapButton(tester, 'Diesem Server vertrauen');
    expect(source.calls, contains('trustPeer 3 $_fingerprint'));
    expect(
      find.text('Die neue Zertifizierungsstelle von „Studio“ ist angenommen.'),
      findsOneWidget,
    );

    // Each opening of the menu asks the peers again.
    source.checks.remove(4);
    await _openMenu(tester);
    expect(find.textContaining('Zertifikat geändert'), findsNothing);
    expect(find.text('Bereit'), findsNWidgets(4));
  });

  testWidgets('a peer is removed only after a confirmation that says its token '
      'stays there', (tester) async {
    final source = FakeSyncSource(peers: const [_pi]);
    await _open(tester, source);
    await _tapButton(tester, 'Entfernen');
    expect(find.text('„Proberaum-Pi“ entfernen?'), findsOneWidget);
    expect(
      find.textContaining('Das Token auf dem anderen Server bleibt'),
      findsOneWidget,
    );
    await tester.tap(find.text('Abbrechen'));
    await tester.pumpAndSettle();
    expect(source.calls, isNot(contains('removePeer 1')));

    await _tapButton(tester, 'Entfernen');
    await tester.tap(find.widgetWithText(FilledButton, 'Entfernen'));
    await tester.pumpAndSettle();
    expect(source.calls, contains('removePeer 1'));
    expect(find.text('Noch kein anderer Server gekoppelt.'), findsOneWidget);
  });

  testWidgets('the switch "visible on the network" shows the fingerprint and '
      'stays as it was when the server refuses', (tester) async {
    final source = FakeSyncSource(
      visibilityNow: const NetworkVisibility(
        visible: true,
        announced: true,
        fingerprint: _fingerprint,
      ),
    );
    await _open(tester, source);
    expect(find.text('Im Netzwerk sichtbar'), findsOneWidget);
    expect(find.textContaining('Fingerabdruck dieses Servers'), findsOneWidget);
    expect(
      find.text(
        'AB:CD:EF:01:23:45:67:89\nAB:CD:EF:01:23:45:67:89\n'
        'AB:CD:EF:01:23:45:67:89\nAB:CD:EF:01:23:45:67:89',
      ),
      findsOneWidget,
    );

    source.failure = const ServerReason('discovery_unavailable');
    await tester.tap(find.byType(Switch));
    await tester.pumpAndSettle();
    expect(source.calls, contains('setVisibility false'));
    expect(tester.widget<Switch>(find.byType(Switch)).value, isTrue);
    expect(find.textContaining('nicht durchsuchen'), findsOneWidget);

    await tester.tap(find.byType(Switch));
    await tester.pumpAndSettle();
    expect(tester.widget<Switch>(find.byType(Switch)).value, isFalse);
  });

  testWidgets('the preview names a first sync, removals and clocks before '
      'anything is applied', (tester) async {
    final source = FakeSyncSource(
      peers: const [_pi],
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
    await _syncWith(tester, 'Proberaum-Pi');

    expect(find.text('Vorschau der Synchronisation'), findsOneWidget);
    expect(find.textContaining('erste Synchronisation'), findsOneWidget);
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
        peers: const [_pi],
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
      await _syncWith(tester, 'Proberaum-Pi');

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
            peers: const [_pi],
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
    await _syncWith(tester, 'Proberaum-Pi');
    await tester.tap(find.widgetWithText(FilledButton, 'Anwenden'));
    await tester.pump();
    await tester.pump(SyncController.pace);

    expect(find.textContaining('1 von 2 Aufnahmen'), findsOneWidget);
    expect(find.text('Gerade: Zwei'), findsOneWidget);

    await tester.pump(SyncController.pace);
    await tester.pumpAndSettle();
    expect(find.text('Ergebnis der Synchronisation'), findsOneWidget);
    expect(
      find.text(
        'Die Synchronisation ist nicht vollständig. Ein neuer Lauf macht dort '
        'weiter.',
      ),
      findsOneWidget,
    );
    expect(find.text('Eins · Erledigt'), findsOneWidget);
    expect(find.text('Zwei · Fehlgeschlagen'), findsOneWidget);
    expect(find.text('the peer refused'), findsOneWidget);

    await tester.tap(find.widgetWithText(FilledButton, 'Schließen'));
    await tester.pumpAndSettle();
    expect(find.text('Ergebnis der Synchronisation'), findsNothing);
  });

  testWidgets('a running sync is shown instead of the menu; an ended one '
      'leaves the menu', (tester) async {
    final source = FakeSyncSource(peers: const [_pi])
      ..startedElsewhere = true
      ..statuses = const [
        SyncStatus(
          running: true,
          progress: SyncProgress(total: 2, done: 1, current: 'Zwei'),
        ),
      ];
    await _open(tester, source);
    await tester.tap(find.byTooltip('Synchronisieren'));
    await tester.pump();
    await tester.pump();
    expect(find.text('Gerade: Zwei'), findsOneWidget);
    expect(_menuEntry('Proberaum-Pi'), findsNothing);
    // Ends the following at a steady pace.
    await tester.pumpWidget(const SizedBox());

    final ended = FakeSyncSource(peers: const [_pi])
      ..startedElsewhere = true
      ..statuses = const [
        SyncStatus(
          hasLastRun: true,
          report: SyncReport(cancelled: false, completed: true, items: []),
        ),
      ];
    await _open(tester, ended);
    await tester.tap(find.byTooltip('Synchronisieren'));
    await tester.pumpAndSettle();
    expect(_menuEntry('Proberaum-Pi'), findsOneWidget);
    expect(find.text('Ergebnis der Synchronisation'), findsNothing);
  });

  testWidgets('a preview that cannot be made says why and can be tried again', (
    tester,
  ) async {
    final source = FakeSyncSource(peers: const [_pi])
      ..failure = const ServerReason('peer_unreachable');
    await _open(tester, source);
    await _syncWith(tester, 'Proberaum-Pi');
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
      peers: const [_pi],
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
    expect(
      find.text('Noch keine vollständige Synchronisation'),
      findsOneWidget,
    );
    expect(find.textContaining('Letzte Synchronisation'), findsOneWidget);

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

    testWidgets('outside the desktop application the admin finds only the '
        'servers that synced and the switch', (tester) async {
      await pump(
        tester,
        const Rights(role: UserRole.admin, canSyncLibrary: true),
      );
      await tester.tap(find.byIcon(Icons.settings_outlined));
      await tester.pumpAndSettle();
      expect(find.text('Synchronisation'), findsOneWidget);
      expect(
        find.text('Server, die mit diesem synchronisiert haben'),
        findsOneWidget,
      );
      expect(find.text('Im Netzwerk sichtbar'), findsOneWidget);
      expect(find.text('Server hinzufügen'), findsNothing);
      expect(find.text('Andere Server'), findsNothing);
    });
  });
}
