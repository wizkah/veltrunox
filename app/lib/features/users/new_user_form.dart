import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../access/access_models.dart';
import '../access/access_texts.dart';
import '../access/failure_notice.dart';
import '../access/password_field.dart';
import 'users_texts.dart';

/// The fields of a new user: name, first password and role, with "Cancel"
/// and "Create". A refusal by the server shows above the fields, where the
/// person just acted.
class NewUserForm extends StatefulWidget {
  const NewUserForm({
    required this.policy,
    required this.onCreate,
    required this.onCancel,
    super.key,
  });

  final PasswordPolicy policy;
  final VoidCallback onCancel;

  /// Resolves to the failure, or `null` once the user exists.
  final Future<AccessFailure?> Function(
    String userName,
    String password,
    UserRole role,
  )
  onCreate;

  @override
  State<NewUserForm> createState() => _NewUserFormState();
}

class _NewUserFormState extends State<NewUserForm> {
  final _userName = TextEditingController();
  final _password = TextEditingController();
  final _repeat = TextEditingController();
  UserRole _role = UserRole.user;
  bool _submitted = false;
  bool _busy = false;
  AccessFailure? _failure;

  @override
  void dispose() {
    _userName.dispose();
    _password.dispose();
    _repeat.dispose();
    super.dispose();
  }

  String? get _nameError =>
      _submitted && _userName.text.trim().isEmpty ? UsersTexts.required : null;

  String? get _passwordError {
    if (!_submitted) return null;
    final problem = widget.policy.check(_password.text);
    return problem == null
        ? null
        : AccessTexts.passwordProblem(widget.policy, problem);
  }

  String? get _repeatError =>
      _submitted && _repeat.text != _password.text ? UsersTexts.mismatch : null;

  Future<void> _submit() async {
    setState(() => _submitted = true);
    if (_nameError != null || _passwordError != null || _repeatError != null) {
      return;
    }
    setState(() {
      _busy = true;
      _failure = null;
    });
    final failure = await widget.onCreate(
      _userName.text,
      _password.text,
      _role,
    );
    if (!mounted) return;
    setState(() {
      _busy = false;
      _failure = failure;
      if (failure == null) {
        _userName.clear();
        _password.clear();
        _repeat.clear();
        _submitted = false;
      }
    });
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      FailureNotice(failure: _failure),
      TextField(
        controller: _userName,
        decoration: InputDecoration(
          labelText: UsersTexts.userName,
          errorText: _nameError,
        ),
      ),
      const SizedBox(height: AppSpace.s2),
      PasswordField(
        controller: _password,
        label: AccessTexts.password,
        helper: AccessTexts.passwordRule(widget.policy),
        error: _passwordError,
        textInputAction: TextInputAction.next,
      ),
      const SizedBox(height: AppSpace.s2),
      PasswordField(
        controller: _repeat,
        label: UsersTexts.repeatPassword,
        error: _repeatError,
      ),
      const SizedBox(height: AppSpace.s2),
      DropdownButtonFormField<UserRole>(
        initialValue: _role,
        style: Theme.of(context).textTheme.bodyMedium,
        decoration: InputDecoration(labelText: UsersTexts.role),
        items: [
          DropdownMenuItem(
            value: UserRole.user,
            child: Text(UsersTexts.roleUser),
          ),
          DropdownMenuItem(
            value: UserRole.admin,
            child: Text(UsersTexts.roleAdmin),
          ),
        ],
        onChanged: (role) => setState(() => _role = role ?? _role),
      ),
      const SizedBox(height: AppSpace.s3),
      Wrap(
        alignment: WrapAlignment.end,
        spacing: AppSpace.s2,
        runSpacing: AppSpace.s2,
        children: [
          ActionButton(
            label: UsersTexts.cancel,
            kind: ActionKind.secondary,
            onPressed: _busy ? null : widget.onCancel,
          ),
          ActionButton(
            label: UsersTexts.create,
            icon: Icons.person_add_alt,
            loading: _busy,
            onPressed: _submit,
          ),
        ],
      ),
    ],
  );
}
