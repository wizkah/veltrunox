import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/server_reason.dart';
import 'fingerprint_text.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// The trust step of the pairing: an authority the system does not trust is
/// compared by its fingerprint; a plain connection needs a deliberate
/// confirmation, a checkbox and a button of its own.
class FingerprintCheck extends StatefulWidget {
  const FingerprintCheck({
    required this.server,
    required this.onTrust,
    required this.onCancel,
    this.changed = false,
    this.busy = false,
    this.failure,
    super.key,
  });

  final ProbedServer server;

  /// The authority of a known peer changed.
  final bool changed;
  final bool busy;
  final ServerReason? failure;
  final VoidCallback onTrust;
  final VoidCallback onCancel;

  @override
  State<FingerprintCheck> createState() => _FingerprintCheckState();
}

class _FingerprintCheckState extends State<FingerprintCheck> {
  bool _plainConfirmed = false;

  @override
  Widget build(BuildContext context) {
    final plain = widget.server.transport == ServerTransport.plain;
    final authority = widget.server.authorityName ?? widget.server.name;
    final failure = widget.failure;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: [
        Row(
          children: [
            Icon(
              plain || widget.changed
                  ? Icons.warning_amber_outlined
                  : Icons.verified_user_outlined,
              color: AppColors.warning,
            ),
            const SizedBox(width: AppSpace.s2),
            Expanded(
              child: Text(
                plain
                    ? SyncTexts.unencryptedTitle
                    : widget.changed
                    ? SyncTexts.changedTitle
                    : SyncTexts.untrustedTitle,
                style: Theme.of(context).textTheme.titleSmall,
              ),
            ),
          ],
        ),
        const SizedBox(height: AppSpace.s2),
        Text('${widget.server.name} · ${widget.server.url}'),
        const SizedBox(height: AppSpace.s2),
        if (plain) ...[
          Text(SyncTexts.unencryptedMessage),
          const SizedBox(height: AppSpace.s2),
          CheckboxListTile(
            value: _plainConfirmed,
            contentPadding: EdgeInsets.zero,
            controlAffinity: ListTileControlAffinity.leading,
            title: Text(SyncTexts.unencryptedConfirm),
            onChanged: (value) =>
                setState(() => _plainConfirmed = value ?? false),
          ),
        ] else ...[
          Text(
            widget.changed
                ? SyncTexts.changedMessage(authority)
                : SyncTexts.untrustedMessage(authority),
          ),
          const SizedBox(height: AppSpace.s3),
          Text(
            SyncTexts.fingerprint,
            style: const TextStyle(color: AppColors.textSecondary),
          ),
          FingerprintText(widget.server.fingerprint ?? ''),
        ],
        if (failure != null) ...[
          const SizedBox(height: AppSpace.s2),
          Text(
            serverReasonText(failure),
            style: const TextStyle(color: AppColors.error),
          ),
        ],
        const SizedBox(height: AppSpace.s3),
        Wrap(
          spacing: AppSpace.s3,
          runSpacing: AppSpace.s2,
          children: [
            ActionButton(
              label: plain ? SyncTexts.pairUnencrypted : SyncTexts.trustServer,
              kind: plain ? ActionKind.danger : ActionKind.primary,
              loading: widget.busy,
              onPressed: plain && !_plainConfirmed ? null : widget.onTrust,
            ),
            ActionButton(
              label: SyncTexts.cancel,
              kind: ActionKind.secondary,
              onPressed: widget.onCancel,
            ),
          ],
        ),
      ],
    );
  }
}
