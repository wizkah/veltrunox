import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/activity_status.dart';
import '../../shared_ui/server_reason.dart';
import 'admin_sign_in_form.dart';
import 'fingerprint_check.dart';
import 'pair_controller.dart';
import 'server_finder.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// Pairs with another server one step at a time: find, trust, sign in. Opened
/// for a peer, it pairs that one again or compares its changed authority.
/// Resolves to the peer once it is paired or trusted again.
class PairDialog extends ConsumerStatefulWidget {
  const PairDialog({this.pairAgain, this.changed, super.key});

  /// A peer whose sign-in is to be repeated; its sync state is kept.
  final SyncPeer? pairAgain;

  /// A peer whose changed authority is to be compared.
  final SyncPeer? changed;

  static Future<PairDone?> show(
    BuildContext context, {
    SyncPeer? pairAgain,
    SyncPeer? changed,
  }) => showDialog<PairDone>(
    context: context,
    builder: (_) => PairDialog(pairAgain: pairAgain, changed: changed),
  );

  @override
  ConsumerState<PairDialog> createState() => _PairDialogState();
}

class _PairDialogState extends ConsumerState<PairDialog> {
  @override
  void initState() {
    super.initState();
    final again = widget.pairAgain;
    final changed = widget.changed;
    Future.microtask(() {
      final controller = ref.read(pairControllerProvider.notifier);
      if (changed != null) {
        controller.checkChanged(changed);
      } else if (again != null) {
        controller.check(again.url);
      }
    });
  }

  bool get _forPeer => widget.pairAgain != null || widget.changed != null;

  void _cancel() {
    if (_forPeer) {
      Navigator.of(context).pop();
    } else {
      ref.read(pairControllerProvider.notifier).back();
    }
  }

  @override
  Widget build(BuildContext context) {
    ref.listen(pairControllerProvider, (_, step) {
      if (step is PairDone) Navigator.of(context).pop(step);
    });
    final step = ref.watch(pairControllerProvider);
    final controller = ref.read(pairControllerProvider.notifier);
    return Dialog(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 520, maxHeight: 720),
        child: Padding(
          padding: const EdgeInsets.all(AppSpace.s4),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      widget.pairAgain?.name ??
                          widget.changed?.name ??
                          SyncTexts.pairTitle,
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                  ),
                  IconButton(
                    tooltip: SyncTexts.close,
                    icon: const Icon(Icons.close),
                    onPressed: () => Navigator.of(context).pop(),
                  ),
                ],
              ),
              const SizedBox(height: AppSpace.s3),
              Flexible(
                child: SingleChildScrollView(
                  child: switch (step) {
                    PairFind() => _find(step, controller),
                    PairChecking(:final url) => ActivityStatus(
                      state: ActivityState.loading,
                      label: '${SyncTexts.checkingServer}\n$url',
                    ),
                    PairTrust() => FingerprintCheck(
                      server: step.server,
                      changed: step.changed,
                      busy: step.busy,
                      failure: step.failure,
                      onTrust: controller.trust,
                      onCancel: _cancel,
                    ),
                    PairSignIn() => AdminSignInForm(
                      serverName: step.server.name,
                      busy: step.busy,
                      failure: step.failure,
                      onSignIn: controller.signIn,
                      onCancel: _cancel,
                    ),
                    PairDone() => const SizedBox.shrink(),
                  },
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _find(PairFind step, PairController controller) {
    final failure = step.failure;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: [
        if (failure != null) ...[
          Text(
            serverReasonText(failure),
            style: const TextStyle(color: AppColors.error),
          ),
          const SizedBox(height: AppSpace.s3),
        ],
        if (_forPeer)
          Align(
            alignment: Alignment.centerLeft,
            child: ActionButton(
              label: SyncTexts.close,
              kind: ActionKind.secondary,
              onPressed: () => Navigator.of(context).pop(),
            ),
          )
        else
          ServerFinder(
            found: step.found,
            searching: step.searching,
            onSearch: controller.search,
            onCheck: controller.check,
          ),
      ],
    );
  }
}
