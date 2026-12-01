import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/server_reason.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// Sets the other server up: name, address and token, and its certificate
/// authority if it has one of its own. The server checks the connection before
/// it keeps anything; what it says shows above the fields.
class PeerFormDialog extends StatefulWidget {
  const PeerFormDialog({required this.onSave, this.current, super.key});

  /// Resolves to why it was not kept, or `null` once the other server answered.
  final Future<ServerReason?> Function(SyncPeerSetup setup) onSave;

  /// The peer being changed; its token is never known here.
  final SyncPeer? current;

  static Future<void> show(
    BuildContext context, {
    required Future<ServerReason?> Function(SyncPeerSetup setup) onSave,
    SyncPeer? current,
  }) => showDialog<void>(
    context: context,
    builder: (_) => PeerFormDialog(onSave: onSave, current: current),
  );

  @override
  State<PeerFormDialog> createState() => _PeerFormDialogState();
}

class _PeerFormDialogState extends State<PeerFormDialog> {
  late final _name = TextEditingController(text: widget.current?.name);
  late final _url = TextEditingController(text: widget.current?.url);
  final _token = TextEditingController();
  final _ca = TextEditingController();
  bool _submitted = false;
  bool _busy = false;
  ServerReason? _failure;

  @override
  void dispose() {
    _name.dispose();
    _url.dispose();
    _token.dispose();
    _ca.dispose();
    super.dispose();
  }

  String? _missing(TextEditingController controller) =>
      _submitted && controller.text.trim().isEmpty ? SyncTexts.required : null;

  Future<void> _submit() async {
    setState(() => _submitted = true);
    if ([_name, _url, _token].any((field) => field.text.trim().isEmpty)) return;
    setState(() {
      _busy = true;
      _failure = null;
    });
    final failure = await widget.onSave(
      SyncPeerSetup(
        name: _name.text.trim(),
        url: _url.text.trim(),
        token: _token.text.trim(),
        caPem: _ca.text.trim().isEmpty ? null : _ca.text.trim(),
      ),
    );
    if (!mounted) return;
    if (failure == null) {
      Navigator.of(context).pop();
    } else {
      setState(() {
        _busy = false;
        _failure = failure;
      });
    }
  }

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(SyncTexts.formTitle),
    content: SizedBox(
      width: 480,
      child: SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (_failure != null) ...[
              Semantics(
                liveRegion: true,
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Icon(
                      Icons.error_outline,
                      color: AppColors.error,
                      size: AppSpace.s4,
                    ),
                    const SizedBox(width: AppSpace.s2),
                    Expanded(child: Text(serverReasonText(_failure!))),
                  ],
                ),
              ),
              const SizedBox(height: AppSpace.s3),
            ],
            TextField(
              controller: _name,
              enabled: !_busy,
              decoration: InputDecoration(
                labelText: SyncTexts.name,
                hintText: SyncTexts.nameHint,
                errorText: _missing(_name),
              ),
            ),
            const SizedBox(height: AppSpace.s2),
            TextField(
              controller: _url,
              enabled: !_busy,
              keyboardType: TextInputType.url,
              decoration: InputDecoration(
                labelText: SyncTexts.address,
                hintText: SyncTexts.addressHint,
                errorText: _missing(_url),
              ),
            ),
            const SizedBox(height: AppSpace.s2),
            TextField(
              controller: _token,
              enabled: !_busy,
              obscureText: true,
              enableSuggestions: false,
              autocorrect: false,
              decoration: InputDecoration(
                labelText: SyncTexts.token,
                helperText: SyncTexts.tokenHint,
                helperMaxLines: 3,
                errorText: _missing(_token),
              ),
            ),
            const SizedBox(height: AppSpace.s2),
            TextField(
              controller: _ca,
              enabled: !_busy,
              minLines: 2,
              maxLines: 5,
              decoration: InputDecoration(
                labelText: SyncTexts.certificate,
                helperText: SyncTexts.certificateHint,
                helperMaxLines: 3,
              ),
            ),
          ],
        ),
      ),
    ),
    actions: [
      ActionButton(
        label: SyncTexts.cancel,
        kind: ActionKind.secondary,
        onPressed: _busy ? null : () => Navigator.of(context).pop(),
      ),
      ActionButton(
        label: _busy ? SyncTexts.checking : SyncTexts.save,
        loading: _busy,
        onPressed: _submit,
      ),
    ],
  );
}
