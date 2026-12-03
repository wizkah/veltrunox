import 'package:material_ui/material_ui.dart';

import '../access/access_models.dart';
import 'new_user_form.dart';
import 'users_texts.dart';

/// A small dialog to create one user. It closes once the user exists; a
/// refusal by the server stays in it.
class NewUserDialog extends StatelessWidget {
  const NewUserDialog({
    required this.policy,
    required this.onCreate,
    super.key,
  });

  final PasswordPolicy policy;

  /// Resolves to the failure, or `null` once the user exists.
  final Future<AccessFailure?> Function(
    String userName,
    String password,
    UserRole role,
  )
  onCreate;

  static Future<void> show(
    BuildContext context, {
    required PasswordPolicy policy,
    required Future<AccessFailure?> Function(
      String userName,
      String password,
      UserRole role,
    )
    onCreate,
  }) => showDialog<void>(
    context: context,
    builder: (_) => NewUserDialog(policy: policy, onCreate: onCreate),
  );

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(UsersTexts.newUser),
    content: SizedBox(
      width: 360,
      child: SingleChildScrollView(
        child: NewUserForm(
          policy: policy,
          onCancel: () => Navigator.of(context).pop(),
          onCreate: (name, password, role) async {
            final failure = await onCreate(name, password, role);
            if (failure == null && context.mounted) {
              Navigator.of(context).pop();
            }
            return failure;
          },
        ),
      ),
    ),
  );
}
