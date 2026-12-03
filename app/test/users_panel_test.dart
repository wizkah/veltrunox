import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/design/theme/app_theme.dart';
import 'package:veltrunox_app/features/access/access_models.dart';
import 'package:veltrunox_app/features/users/user_models.dart';
import 'package:veltrunox_app/features/users/user_source.dart';
import 'package:veltrunox_app/features/users/users_controller.dart';
import 'package:veltrunox_app/features/users/users_panel.dart';
import 'package:veltrunox_app/shared_ui/server_reason.dart';

class _FakeUsers implements UserSource {
  final users = [
    const ManagedUser(
      id: 1,
      userName: 'root',
      role: UserRole.admin,
      active: true,
    ),
    const ManagedUser(
      id: 2,
      userName: 'ann',
      role: UserRole.user,
      active: true,
    ),
  ];
  bool guest = false;
  var policy = PasswordPolicy.standard;
  AccessFailure? failure;
  final calls = <String>[];

  void _maybeFail() {
    final failure = this.failure;
    if (failure != null) throw AccessException(failure);
  }

  @override
  Future<UserAdministration> load() async => UserAdministration(
    users: List.of(users),
    guestEnabled: guest,
    passwordPolicy: policy,
  );

  @override
  Future<void> create({
    required String userName,
    required String password,
    required UserRole role,
  }) async {
    _maybeFail();
    calls.add('create:$userName:${role.name}');
    users.add(
      ManagedUser(
        id: users.length + 1,
        userName: userName,
        role: role,
        active: true,
      ),
    );
  }

  @override
  Future<void> change(
    int id, {
    UserRole? role,
    bool? active,
    String? password,
  }) async {
    _maybeFail();
    calls.add('change:$id:${role?.name}:$active:${password != null}');
    final index = users.indexWhere((user) => user.id == id);
    final user = users[index];
    users[index] = ManagedUser(
      id: id,
      userName: user.userName,
      role: role ?? user.role,
      active: active ?? user.active,
    );
  }

  @override
  Future<void> delete(int id) async {
    _maybeFail();
    calls.add('delete:$id');
    users.removeWhere((user) => user.id == id);
  }

  @override
  Future<void> setGuestAccess({required bool enabled}) async {
    _maybeFail();
    calls.add('guest:$enabled');
    guest = enabled;
  }

  @override
  Future<void> setPasswordPolicy(PasswordPolicy policy) async {
    _maybeFail();
    calls.add('policy:${policy.name}');
    this.policy = policy;
  }
}

Future<_FakeUsers> _open(WidgetTester tester) async {
  tester.view.physicalSize = const Size(900, 1200);
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  final source = _FakeUsers();
  await tester.pumpWidget(
    ProviderScope(
      overrides: [userSourceProvider.overrideWithValue(source)],
      child: MaterialApp(
        theme: buildAppTheme(),
        home: const Scaffold(body: SingleChildScrollView(child: UsersPanel())),
      ),
    ),
  );
  await tester.pumpAndSettle();
  return source;
}

/// "New user" below the list opens the small dialog with the form.
Future<void> _toForm(WidgetTester tester) async {
  await tester.tap(find.widgetWithText(FilledButton, 'Neuer Benutzer'));
  await tester.pumpAndSettle();
}

/// Both fields of the new user's password: the password and its repeat.
Future<void> _enterPassword(WidgetTester tester, String text) async {
  await tester.enterText(find.widgetWithText(TextField, 'Passwort'), text);
  await tester.enterText(
    find.widgetWithText(TextField, 'Passwort wiederholen'),
    text,
  );
}

/// A field of the password dialog.
Finder _inDialog(String label) => find.descendant(
  of: find.byType(AlertDialog),
  matching: find.widgetWithText(TextField, label),
);

void main() {
  testWidgets('lists the users and the guest switch', (tester) async {
    await _open(tester);

    expect(find.text('root'), findsOneWidget);
    expect(find.text('ann'), findsOneWidget);
    expect(find.text('Gastzugang'), findsOneWidget);
  });

  testWidgets('switching guest access goes to the server', (tester) async {
    final source = await _open(tester);

    await tester.tap(find.byType(Switch).first);
    await tester.pumpAndSettle();

    expect(source.calls, ['guest:true']);
    expect(source.guest, isTrue);
  });

  testWidgets('deactivating a user goes to the server', (tester) async {
    final source = await _open(tester);

    await tester.tap(find.byType(Switch).at(3));
    await tester.pumpAndSettle();

    expect(source.calls, ['change:2:null:false:false']);
    expect(find.text('Deaktiviert'), findsOneWidget);
  });

  testWidgets('a new user is created and appears in the list', (tester) async {
    final source = await _open(tester);

    await _toForm(tester);
    await tester.enterText(
      find.widgetWithText(TextField, 'Benutzername'),
      'bo',
    );
    await _enterPassword(tester, 'a long enough password');
    await tester.tap(find.widgetWithText(FilledButton, 'Anlegen'));
    await tester.pumpAndSettle();

    expect(source.calls, ['create:bo:user']);
    expect(find.text('bo'), findsOneWidget);
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('"Cancel" closes the dialog of a new user without asking the '
      'server', (tester) async {
    final source = await _open(tester);

    await _toForm(tester);
    await tester.tap(find.widgetWithText(OutlinedButton, 'Abbrechen'));
    await tester.pumpAndSettle();

    expect(find.byType(AlertDialog), findsNothing);
    expect(source.calls, isEmpty);
  });

  testWidgets('a short password is refused at the field', (tester) async {
    final source = await _open(tester);

    await _toForm(tester);
    await tester.enterText(
      find.widgetWithText(TextField, 'Benutzername'),
      'bo',
    );
    await _enterPassword(tester, 'short');
    await tester.tap(find.widgetWithText(FilledButton, 'Anlegen'));
    await tester.pumpAndSettle();

    expect(find.text('Mindestens 6 Zeichen.'), findsOneWidget);
    expect(source.calls, isEmpty);
  });

  testWidgets('a differing repeat is refused at its field', (tester) async {
    final source = await _open(tester);

    await _toForm(tester);
    await tester.enterText(
      find.widgetWithText(TextField, 'Benutzername'),
      'bo',
    );
    await tester.enterText(
      find.widgetWithText(TextField, 'Passwort'),
      'a long enough password',
    );
    await tester.enterText(
      find.widgetWithText(TextField, 'Passwort wiederholen'),
      'another one',
    );
    await tester.tap(find.widgetWithText(FilledButton, 'Anlegen'));
    await tester.pumpAndSettle();

    expect(
      find.text('Die beiden Passwörter sind verschieden.'),
      findsOneWidget,
    );
    expect(source.calls, isEmpty);
  });

  testWidgets('the admin sets another user\'s password after repeating it', (
    tester,
  ) async {
    final source = await _open(tester);

    await tester.tap(find.byIcon(Icons.key).last);
    await tester.pumpAndSettle();
    await tester.enterText(
      _inDialog('Neues Passwort'),
      'a long enough password',
    );
    await tester.enterText(
      _inDialog('Passwort wiederholen'),
      'a long enough passwor',
    );
    await tester.tap(find.widgetWithText(FilledButton, 'Speichern'));
    await tester.pumpAndSettle();
    expect(
      find.text('Die beiden Passwörter sind verschieden.'),
      findsOneWidget,
    );
    expect(source.calls, isEmpty);

    await tester.enterText(
      _inDialog('Passwort wiederholen'),
      'a long enough password',
    );
    await tester.tap(find.widgetWithText(FilledButton, 'Speichern'));
    await tester.pumpAndSettle();
    expect(source.calls, ['change:2:null:null:true']);
    expect(
      find.text('Passwort geändert. Der Benutzer ist überall abgemeldet.'),
      findsOneWidget,
    );
  });

  testWidgets(
    'the admin switches to strict rules, which the forms then ask for',
    (tester) async {
      final source = await _open(tester);

      await tester.tap(find.text('Strenge Passwortregeln'));
      await tester.pumpAndSettle();
      expect(source.calls, ['policy:strict']);

      await _toForm(tester);
      await tester.enterText(
        find.widgetWithText(TextField, 'Benutzername'),
        'bo',
      );
      await _enterPassword(tester, 'longenough1!');
      await tester.tap(find.widgetWithText(FilledButton, 'Anlegen'));
      await tester.pumpAndSettle();
      expect(find.text('Es fehlt ein Großbuchstabe.'), findsOneWidget);
      expect(source.calls, ['policy:strict']);

      await _enterPassword(tester, 'Longenough1!');
      await tester.tap(find.widgetWithText(FilledButton, 'Anlegen'));
      await tester.pumpAndSettle();
      expect(source.calls, ['policy:strict', 'create:bo:user']);
    },
  );

  testWidgets('a refusal by the server is shown where the person acted', (
    tester,
  ) async {
    final source = await _open(tester);
    source.failure = const Refused(ServerReason('user_name_taken'));

    await _toForm(tester);
    await tester.enterText(
      find.widgetWithText(TextField, 'Benutzername'),
      'ann',
    );
    await _enterPassword(tester, 'a long enough password');
    await tester.tap(find.widgetWithText(FilledButton, 'Anlegen'));
    await tester.pumpAndSettle();

    expect(
      find.text('Ein Benutzer mit diesem Namen gibt es schon.'),
      findsOneWidget,
    );
  });

  testWidgets('deleting asks first and names the user', (tester) async {
    final source = await _open(tester);

    await tester.tap(find.byTooltip('Löschen').last);
    await tester.pumpAndSettle();
    expect(find.text('Benutzer „ann“ löschen?'), findsOneWidget);
    expect(source.calls, isEmpty);

    await tester.tap(find.widgetWithText(FilledButton, 'Löschen'));
    await tester.pumpAndSettle();

    expect(source.calls, ['delete:2']);
    expect(find.text('ann'), findsNothing);
  });

  testWidgets('a refused change says so at the bottom', (tester) async {
    final source = await _open(tester);
    source.failure = const Refused(ServerReason('last_admin'));

    await tester.tap(find.byType(Switch).at(1));
    await tester.pumpAndSettle();

    expect(
      find.text('Mindestens ein aktiver Admin muss bleiben.'),
      findsOneWidget,
    );
  });
}
