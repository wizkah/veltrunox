import '../../shared_ui/app_language.dart';
import 'sync_models.dart';

/// User-visible texts of the library sync.
abstract final class SyncTexts {
  static String get title => tr('Synchronisation', 'Sync');
  static String get intro => tr(
    'Die Server, mit denen sich die Bibliothek synchronisiert: Aufnahmen, '
        'Bookmarks, Einstellungen und Spuren. Synchronisiert wird über das '
        'Symbol in der Titelleiste, wo auch neue Server hinzukommen.',
    'The servers the library syncs with: recordings, bookmarks, settings and '
        'stems. Syncs start from the icon in the title bar, where new servers '
        'are added too.',
  );
  static String get loading =>
      tr('Synchronisation wird geladen …', 'Loading sync …');
  static String get failure => tr(
    'Die Synchronisation ließ sich nicht lesen.',
    'The sync could not be read.',
  );
  static String get retry => tr('Erneut versuchen', 'Try again');
  static String get close => tr('Schließen', 'Close');
  static String get cancel => tr('Abbrechen', 'Cancel');

  // Peers.
  static String get peersTitle => tr('Andere Server', 'Other servers');
  static String get noPeers =>
      tr('Noch kein anderer Server gekoppelt.', 'No other server paired yet.');
  static String get addServer => tr('Server hinzufügen', 'Add server');
  static String get remove => tr('Entfernen', 'Remove');
  static String get menu => tr('Synchronisieren', 'Sync');
  static String get menuTitle => tr('Synchronisieren mit …', 'Sync with …');
  static String get pairAgain => tr('Erneut koppeln', 'Pair again');
  static String get compareFingerprint =>
      tr('Fingerabdruck vergleichen', 'Compare fingerprint');
  static String get unencrypted => tr('unverschlüsselt', 'unencrypted');
  static String get neverSynced =>
      tr('Noch nicht synchronisiert', 'Not synced yet');
  static String get checkingPeer => tr('Wird geprüft …', 'Checking …');
  static String get syncRunning =>
      tr('Die Synchronisation läuft.', 'The sync is running.');

  static String condition(PeerCondition condition, String? detail) =>
      switch (condition) {
        PeerCondition.ready => tr('Bereit', 'Ready'),
        PeerCondition.unreachable =>
          tr(
                'Nicht erreichbar. Adresse und Netz prüfen.',
                'Not reachable. Check the address and the network.',
              ) +
              (detail == null || detail.isEmpty ? '' : '\n($detail)'),
        PeerCondition.pairAgain => tr(
          'Erneut koppeln: Der andere Server lehnt den Zugang ab; vielleicht '
              'wurde er dort widerrufen.',
          'Pair again: the other server refuses the access; it may have been '
              'revoked there.',
        ),
        PeerCondition.tooOld => tr(
          'Der andere Server ist zu alt: Er kann noch nicht synchronisieren.',
          'The other server is too old: it cannot sync yet.',
        ),
        PeerCondition.certificateChanged => tr(
          'Zertifikat geändert: Die Zertifizierungsstelle ist nicht mehr die '
              'angenommene. Erst nach Vergleich des Fingerabdrucks wieder '
              'nutzbar.',
          'Certificate changed: the certificate authority is no longer the '
              'one accepted. Usable again only after comparing the '
              'fingerprint.',
        ),
        PeerCondition.nameMismatch => tr(
          'Der Name passt nicht zum Zertifikat. Entfernen und mit dem Namen '
              'oder der IP-Adresse koppeln, die der Server anzeigt.',
          'The name does not match the certificate. Remove it and pair with '
              'the name or IP address the server shows.',
        ),
        PeerCondition.otherServer => tr(
          'Unter der Adresse antwortet jetzt ein anderer Server als der '
              'gekoppelte.',
          'Another server than the paired one now answers at the address.',
        ),
      };

  static String removeTitle(String name) =>
      tr('„$name“ entfernen?', 'Remove “$name”?');
  static String get removeMessage => tr(
    'Die Bibliotheken bleiben, wie sie sind; eine spätere Synchronisation mit '
        'ihm beginnt wie eine erste. Das Token auf dem anderen Server bleibt, bis '
        'es dort widerrufen wird.',
    'The libraries stay as they are; a later sync with it starts like a '
        'first one. The token on the other server stays until it is revoked '
        'there.',
  );

  // Pairing.
  static String get pairTitle => tr('Server hinzufügen', 'Add server');
  static String get search => tr('Suchen', 'Search');
  static String get searchAgain => tr('Erneut suchen', 'Search again');
  static String get searching => tr(
    'Das lokale Netzwerk wird durchsucht …',
    'Searching the local network …',
  );
  static String get searchHint => tr(
    'Gefunden zu werden heißt nichts über Vertrauen; das prüft der nächste '
        'Schritt.',
    'Being found means nothing about trust; the next step checks that.',
  );
  static String get nothingFound => tr(
    'Im lokalen Netzwerk wurde kein weiterer Server gefunden.',
    'No other server was found on the local network.',
  );
  static String get byHand => tr(
    'Oder die Adresse von Hand eingeben:',
    'Or enter the address by hand:',
  );
  static String get address => tr('Adresse', 'Address');
  static String get addressHint => 'pinsplayer.local:8443';
  static String get required => tr('Bitte ausfüllen', 'Please fill in');
  static String get check => tr('Prüfen', 'Check');
  static String get checkingServer =>
      tr('Der Server wird geprüft …', 'Checking the server …');
  static String get back => tr('Zurück', 'Back');

  static String get untrustedTitle =>
      tr('Diesem Server wird nicht vertraut', 'This server is not trusted');
  static String untrustedMessage(String authority) => tr(
    'Der Server hat eine eigene Zertifizierungsstelle („$authority“). Bitte '
        'den Fingerabdruck mit dem vergleichen, den der Server in seinen '
        'Einstellungen unter „Synchronisation“ zeigt.',
    'The server has its own certificate authority (“$authority”). Please '
        'compare the fingerprint with the one the server shows in its '
        'settings under “Sync”.',
  );
  static String get changedTitle => tr(
    'Die Zertifizierungsstelle hat sich geändert',
    'The certificate authority has changed',
  );
  static String changedMessage(String authority) => tr(
    'Der Server zeigt jetzt eine andere Zertifizierungsstelle („$authority“). '
        'Das kann auch ein anderer Server sein. Nur annehmen, wenn der '
        'Fingerabdruck mit dem übereinstimmt, den der Server in seinen '
        'Einstellungen zeigt.',
    'The server now shows another certificate authority (“$authority”). This '
        'may also be a different server. Accept it only if the fingerprint '
        'matches the one the server shows in its settings.',
  );
  static String get fingerprint =>
      tr('Fingerabdruck (SHA-256)', 'Fingerprint (SHA-256)');
  static String get trustServer =>
      tr('Diesem Server vertrauen', 'Trust this server');
  static String get unencryptedTitle =>
      tr('Die Verbindung ist unverschlüsselt', 'The connection is unencrypted');
  static String get unencryptedMessage => tr(
    'Das Passwort und die ganze Bibliothek gehen lesbar durchs Netz. Nur in '
        'einem Netz koppeln, dem du vertraust.',
    'The password and the whole library travel readable on the network. '
        'Pair only in a network you trust.',
  );
  static String get unencryptedConfirm => tr(
    'Ich habe verstanden, dass alles lesbar übertragen wird.',
    'I understand that everything travels readable.',
  );
  static String get pairUnencrypted =>
      tr('Unverschlüsselt koppeln', 'Pair unencrypted');

  static String signInTitle(String name) =>
      tr('Bei „$name“ als Admin anmelden', 'Sign in to “$name” as an admin');
  static String get signInMessage => tr(
    'Mit dem Konto eines Admins des anderen Servers. Gekoppelt wird mit einem '
        'Token, das dabei entsteht; das Passwort wird nicht gespeichert.',
    'With the account of an admin of the other server. Pairing makes a '
        'token that is kept; the password is not stored.',
  );
  static String get userName => tr('Benutzername', 'User name');
  static String get password => tr('Passwort', 'Password');
  static String get showPassword => tr('Passwort zeigen', 'Show password');
  static String get hidePassword => tr('Passwort verbergen', 'Hide password');
  static String get pair => tr('Koppeln', 'Pair');
  static String paired(String name) =>
      tr('„$name“ ist gekoppelt.', '“$name” is paired.');
  static String trusted(String name) => tr(
    'Die neue Zertifizierungsstelle von „$name“ ist angenommen.',
    'The new certificate authority of “$name” is accepted.',
  );

  // Visibility.
  static String get visible =>
      tr('Im Netzwerk sichtbar', 'Visible on the network');
  static String get visibleHint => tr(
    'Der Server kündigt sich im lokalen Netzwerk an, solange sein '
        'Netzwerkzugang an ist, damit andere Server ihn finden.',
    'The server announces itself on the local network while its network '
        'endpoint is on, so that other servers find it.',
  );
  static String get notAnnounced => tr(
    'Gerade nicht angekündigt: Der Netzwerkzugang ist aus.',
    'Not announced right now: the network endpoint is off.',
  );
  static String get ownFingerprint => tr(
    'Fingerabdruck dieses Servers (SHA-256), zum Vergleich beim Koppeln:',
    'Fingerprint of this server (SHA-256), to compare when pairing:',
  );

  // Known servers.
  static String get counterpartsTitle => tr(
    'Server, die mit diesem synchronisiert haben',
    'Servers that have synced with this one',
  );
  static String get noCounterparts => tr('Noch keiner.', 'None yet.');
  static String get notCompleted =>
      tr('Noch keine vollständige Synchronisation', 'No complete sync yet');
  static String lastSync(int millis) => tr(
    'Letzte Synchronisation: ${moment(millis)}',
    'Last sync: ${moment(millis)}',
  );
  static String get forget => tr('Vergessen', 'Forget');
  static String forgetTitle(String name) =>
      tr('„$name“ vergessen?', 'Forget “$name”?');
  static String get forgetMessage => tr(
    'Kommt der Server später wieder, kann er gelöschte Aufnahmen und '
        'Bookmarks wieder mitbringen.',
    'If the server comes back later, it can bring deleted recordings and '
        'bookmarks back.',
  );

  // The preview.
  static String get previewTitle =>
      tr('Vorschau der Synchronisation', 'Sync preview');
  static String get reading =>
      tr('Beide Bibliotheken werden gelesen …', 'Reading both libraries …');
  static String get firstSync => tr(
    'Das ist die erste Synchronisation mit diesem Server: Es wird nichts '
        'entfernt.',
    'This is the first sync with this server: nothing is removed.',
  );
  static String clockWarning(int seconds) => tr(
    'Die Uhren der beiden Server gehen um $seconds s auseinander. Die '
        'Vorbelegung bei Konflikten kann deshalb falsch sein.',
    'The clocks of the two servers differ by $seconds s. The preselection of '
        'conflicts may therefore be wrong.',
  );
  static String get nothingToDo =>
      tr('Beide Bibliotheken sind gleich.', 'Both libraries are the same.');
  static String unchanged(int count) => tr(
    '$count Aufnahmen sind unverändert.',
    '$count recordings are unchanged.',
  );
  static String removals(int here, int onPeer) {
    final parts = [
      if (onPeer > 0)
        tr('$onPeer auf dem anderen Server', '$onPeer on the other server'),
      if (here > 0) tr('$here hier', '$here here'),
    ].join(tr(' und ', ' and '));
    return tr(
      'Entfernt werden Aufnahmen: $parts.',
      'Recordings are removed: $parts.',
    );
  }

  static String get apply => tr('Anwenden', 'Apply');
  static String get leaveUndecided => tr(
    'Offene Konflikte so lassen, wie sie sind',
    'Leave undecided conflicts as they are',
  );
  static String undecided(int count) => tr(
    '$count Konflikte sind noch offen.',
    '$count conflicts are still open.',
  );

  static String kind(PreviewKind kind) => switch (kind) {
    PreviewKind.toPeer => tr(
      'Neu für den anderen Server',
      'New to the other server',
    ),
    PreviewKind.fromPeer => tr('Neu für diesen Server', 'New to this server'),
    PreviewKind.removedHere => tr('Wird hier entfernt', 'Removed here'),
    PreviewKind.removedOnPeer => tr(
      'Wird auf dem anderen Server entfernt',
      'Removed on the other server',
    ),
    PreviewKind.changes => tr('Unterschiede', 'Differences'),
  };

  static String changes(int toPeer, int fromPeer) => tr(
    '$toPeer Änderungen gehen zum anderen Server, $fromPeer kommen von dort.',
    '$toPeer changes go to the other server, $fromPeer come from it.',
  );
  static String differs(List<String> sources) => tr(
    'Spuren dieser Modelle unterscheiden sich und bleiben: ${sources.join(', ')}.',
    'Stems of these models differ and stay as they are: ${sources.join(', ')}.',
  );

  // Conflicts.
  static String conflictKind(ConflictKind kind) => switch (kind) {
    ConflictKind.title => tr('Titel', 'Title'),
    ConflictKind.settings => tr('Einstellungen', 'Settings'),
    ConflictKind.label => tr('Label', 'Label'),
    ConflictKind.region => tr('Region', 'Region'),
  };
  static String get keepHere =>
      tr('Diesen Server behalten', 'Keep this server’s');
  static String get keepOther => tr('Den anderen behalten', 'Keep the other’s');
  static String get hereValue => tr('Hier', 'Here');
  static String get otherValue => tr('Anderer Server', 'Other server');
  static String get undecidedMark => tr(
    'Offen: die Zeiten reichen nicht, um zu entscheiden.',
    'Open: the times cannot tell.',
  );
  static String get laterMark => tr('Spätere Änderung', 'Later change');
  static String changedAt(int millis) =>
      tr('geändert ${moment(millis)}', 'changed ${moment(millis)}');

  // Running and the report.
  static String get running =>
      tr('Die Synchronisation läuft', 'The sync is running');
  static String progress(int done, int total) =>
      tr('$done von $total Aufnahmen', '$done of $total recordings');
  static String current(String title) => tr('Gerade: $title', 'Now: $title');
  static String get stop => tr('Anhalten', 'Stop');
  static String get stopping => tr(
    'Hält nach der aktuellen Aufnahme an …',
    'Stops after the current recording …',
  );
  static String get reportTitle =>
      tr('Ergebnis der Synchronisation', 'Sync report');
  static String get completed =>
      tr('Die Synchronisation ist vollständig.', 'The sync is complete.');
  static String get incomplete => tr(
    'Die Synchronisation ist nicht vollständig. Ein neuer Lauf macht dort '
        'weiter.',
    'The sync is not complete. A new run goes on from there.',
  );
  static String get stopped =>
      tr('Die Synchronisation wurde angehalten.', 'The sync was stopped.');
  static String get done => tr('Erledigt', 'Done');
  static String get skipped => tr('Übersprungen', 'Skipped');
  static String get failed => tr('Fehlgeschlagen', 'Failed');
  static String closingError(String text) => tr(
    'Der andere Server wurde nicht benachrichtigt: $text',
    'The other server was not told: $text',
  );
  static String get runFailed => tr(
    'Die Synchronisation endete mit einem Fehler.',
    'The sync ended with an error.',
  );

  /// A moment in local time, to the minute.
  static String moment(int millis) {
    final time = DateTime.fromMillisecondsSinceEpoch(millis).toLocal();
    String two(int value) => value.toString().padLeft(2, '0');
    return '${time.year}-${two(time.month)}-${two(time.day)} '
        '${two(time.hour)}:${two(time.minute)}';
  }
}
