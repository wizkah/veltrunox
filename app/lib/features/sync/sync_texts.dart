import '../../shared_ui/app_language.dart';
import 'sync_models.dart';

/// User-visible texts of the library sync.
abstract final class SyncTexts {
  static String get title => tr('Abgleich', 'Sync');
  static String get intro => tr(
    'Gleicht die Bibliothek dieses Servers mit der eines anderen ab: '
        'Aufnahmen, Bookmarks, Einstellungen und Spuren. Zuerst zeigt eine '
        'Vorschau, was sich ändert; geschrieben wird erst nach deiner '
        'Bestätigung.',
    'Brings the library of this server in line with that of another: '
        'recordings, bookmarks, settings and stems. A preview shows first what '
        'changes; nothing is written before you confirm.',
  );
  static String get loading => tr('Abgleich wird geladen …', 'Loading sync …');
  static String get failure =>
      tr('Der Abgleich ließ sich nicht lesen.', 'The sync could not be read.');
  static String get retry => tr('Erneut versuchen', 'Try again');
  static String get close => tr('Schließen', 'Close');
  static String get cancel => tr('Abbrechen', 'Cancel');

  // The other server.
  static String get noPeer => tr(
    'Noch kein anderer Server eingerichtet.',
    'No other server set up yet.',
  );
  static String get setUp => tr('Einrichten', 'Set up');
  static String get change => tr('Ändern', 'Change');
  static String get remove => tr('Entfernen', 'Remove');
  static String get compare => tr('Vergleichen', 'Compare');
  static String peerAddress(String url) => url;
  static String get withCertificate => tr(
    'Mit eigener Zertifizierungsstelle',
    'With its own certificate authority',
  );
  static String get removeTitle =>
      tr('Den anderen Server entfernen?', 'Remove the other server?');
  static String get removeMessage => tr(
    'Die Bibliotheken bleiben, wie sie sind. Ein späterer Abgleich mit ihm '
        'beginnt wie ein erster.',
    'The libraries stay as they are. A later sync with it starts like a first '
        'one.',
  );

  // The form.
  static String get formTitle => tr('Anderer Server', 'Other server');
  static String get name => tr('Name', 'Name');
  static String get nameHint =>
      tr('Zum Beispiel „Proberaum-Pi“', 'For example “rehearsal Pi”');
  static String get address => tr('Adresse', 'Address');
  static String get addressHint => 'https://pinsplayer.local';
  static String get token => tr('Token', 'Token');
  static String get tokenHint => tr(
    'Ein Token mit der Reichweite „Bibliothek abgleichen“, auf dem anderen '
        'Server angelegt.',
    'A token with the reach “Library sync”, made on the other server.',
  );
  static String get certificate => tr(
    'Zertifizierungsstelle (PEM, optional)',
    'Certificate authority (PEM, optional)',
  );
  static String get certificateHint => tr(
    'Nur nötig, wenn der andere Server ein Zertifikat einer eigenen Stelle '
        'hat. Den Text der Datei einfügen.',
    'Only needed if the other server has a certificate from an authority of '
        'its own. Paste the text of the file.',
  );
  static String get required => tr('Bitte ausfüllen', 'Please fill in');
  static String get save => tr('Prüfen und speichern', 'Check and save');
  static String get checking => tr('Wird geprüft …', 'Checking …');

  // Known servers.
  static String get counterpartsTitle => tr(
    'Server, die mit diesem abgeglichen haben',
    'Servers that have synced with this one',
  );
  static String get noCounterparts => tr('Noch keiner.', 'None yet.');
  static String get notCompleted =>
      tr('Noch kein vollständiger Abgleich', 'No complete sync yet');
  static String lastSync(int millis) =>
      tr('Letzter Abgleich: ${moment(millis)}', 'Last sync: ${moment(millis)}');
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
      tr('Vorschau des Abgleichs', 'Sync preview');
  static String get reading =>
      tr('Beide Bibliotheken werden gelesen …', 'Reading both libraries …');
  static String get firstSync => tr(
    'Das ist der erste Abgleich mit diesem Server: Es wird nichts entfernt.',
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
  static String get running => tr('Der Abgleich läuft', 'The sync is running');
  static String progress(int done, int total) =>
      tr('$done von $total Aufnahmen', '$done of $total recordings');
  static String current(String title) => tr('Gerade: $title', 'Now: $title');
  static String get stop => tr('Anhalten', 'Stop');
  static String get stopping => tr(
    'Hält nach der aktuellen Aufnahme an …',
    'Stops after the current recording …',
  );
  static String get reportTitle => tr('Ergebnis des Abgleichs', 'Sync report');
  static String get completed =>
      tr('Der Abgleich ist vollständig.', 'The sync is complete.');
  static String get incomplete => tr(
    'Der Abgleich ist nicht vollständig. Ein neuer Lauf macht dort weiter.',
    'The sync is not complete. A new run goes on from there.',
  );
  static String get stopped =>
      tr('Der Abgleich wurde angehalten.', 'The sync was stopped.');
  static String get done => tr('Erledigt', 'Done');
  static String get skipped => tr('Übersprungen', 'Skipped');
  static String get failed => tr('Fehlgeschlagen', 'Failed');
  static String closingError(String text) => tr(
    'Der andere Server wurde nicht benachrichtigt: $text',
    'The other server was not told: $text',
  );
  static String get runFailed => tr(
    'Der Abgleich endete mit einem Fehler.',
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
