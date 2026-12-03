import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/server_reason.dart';
import 'sync_texts.dart';

/// The sign-in of an admin of the other server. The password lives only in its
/// field and is handed on once; a refusal keeps the user name.
class AdminSignInForm extends StatefulWidget {
  const AdminSignInForm({
    required this.serverName,
    required this.onSignIn,
    required this.onCancel,
    this.busy = false,
    this.failure,
    super.key,
  });

  final String serverName;
  final bool busy;
  final ServerReason? failure;
  final void Function(String userName, String password) onSignIn;
  final VoidCallback onCancel;

  @override
  State<AdminSignInForm> createState() => _AdminSignInFormState();
}

class _AdminSignInFormState extends State<AdminSignInForm> {
  final _userName = TextEditingController();
  final _password = TextEditingController();
  bool _submitted = false;
  bool _showPassword = false;

  @override
  void didUpdateWidget(AdminSignInForm old) {
    super.didUpdateWidget(old);
    // A refused sign-in asks for the password again.
    if (widget.failure != null && widget.failure != old.failure) {
      _password.clear();
    }
  }

  @override
  void dispose() {
    _userName.dispose();
    _password.dispose();
    super.dispose();
  }

  String? _required(TextEditingController field) =>
      _submitted && field.text.trim().isEmpty ? SyncTexts.required : null;

  void _submit() {
    setState(() => _submitted = true);
    if (_required(_userName) != null || _required(_password) != null) return;
    widget.onSignIn(_userName.text.trim(), _password.text);
  }

  @override
  Widget build(BuildContext context) {
    final failure = widget.failure;
    return AutofillGroup(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            SyncTexts.signInTitle(widget.serverName),
            style: Theme.of(context).textTheme.titleSmall,
          ),
          const SizedBox(height: AppSpace.s2),
          Text(SyncTexts.signInMessage),
          if (failure != null) ...[
            const SizedBox(height: AppSpace.s2),
            Text(
              serverReasonText(failure),
              style: const TextStyle(color: AppColors.error),
            ),
          ],
          const SizedBox(height: AppSpace.s2),
          TextField(
            controller: _userName,
            autofocus: true,
            enabled: !widget.busy,
            decoration: InputDecoration(
              labelText: SyncTexts.userName,
              errorText: _required(_userName),
            ),
          ),
          const SizedBox(height: AppSpace.s2),
          TextField(
            controller: _password,
            enabled: !widget.busy,
            obscureText: !_showPassword,
            enableSuggestions: false,
            autocorrect: false,
            onSubmitted: (_) => _submit(),
            decoration: InputDecoration(
              labelText: SyncTexts.password,
              errorText: _required(_password),
              suffixIcon: IconButton(
                tooltip: _showPassword
                    ? SyncTexts.hidePassword
                    : SyncTexts.showPassword,
                icon: Icon(
                  _showPassword ? Icons.visibility_off : Icons.visibility,
                ),
                onPressed: () => setState(() => _showPassword = !_showPassword),
              ),
            ),
          ),
          const SizedBox(height: AppSpace.s3),
          Wrap(
            spacing: AppSpace.s3,
            runSpacing: AppSpace.s2,
            children: [
              ActionButton(
                label: SyncTexts.pair,
                icon: Icons.link,
                loading: widget.busy,
                onPressed: _submit,
              ),
              ActionButton(
                label: SyncTexts.cancel,
                kind: ActionKind.secondary,
                onPressed: widget.onCancel,
              ),
            ],
          ),
        ],
      ),
    );
  }
}
