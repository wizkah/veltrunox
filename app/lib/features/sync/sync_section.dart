import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/activity_status.dart';
import '../../shared_ui/confirm_dialog.dart';
import '../../shared_ui/server_reason.dart';
import '../../shared_ui/state_notice.dart';
import 'counterparts_controller.dart';
import 'counterparts_list.dart';
import 'peer_card.dart';
import 'peer_controller.dart';
import 'peer_form_dialog.dart';
import 'sync_controller.dart';
import 'sync_dialog.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// The section "Sync" of the settings: the other server, a way to compare the
/// libraries and the servers that have synced with this one. A sync that runs
/// or ended since the dialog was closed is taken up again when the section opens.
class SyncSection extends ConsumerStatefulWidget {
  const SyncSection({super.key});

  @override
  ConsumerState<SyncSection> createState() => _SyncSectionState();
}

class _SyncSectionState extends ConsumerState<SyncSection> {
  @override
  void initState() {
    super.initState();
    Future.microtask(() async {
      await ref.read(syncControllerProvider.notifier).resume();
      if (mounted && ref.read(syncControllerProvider) is! SyncIdle) {
        await SyncDialog.show(context);
      }
    });
  }

  Future<ServerReason?> _save(SyncPeerSetup setup) =>
      ref.read(peerProvider.notifier).save(setup);

  Future<void> _remove(SyncPeer peer) async {
    final confirmed = await ConfirmDialog.ask(
      context,
      title: SyncTexts.removeTitle,
      message: SyncTexts.removeMessage,
      confirmLabel: SyncTexts.remove,
      cancelLabel: SyncTexts.cancel,
    );
    if (!confirmed || !mounted) return;
    await _say(ref.read(peerProvider.notifier).remove());
  }

  Future<void> _forget(SyncCounterpart counterpart) async {
    final confirmed = await ConfirmDialog.ask(
      context,
      title: SyncTexts.forgetTitle(counterpart.name),
      message: SyncTexts.forgetMessage,
      confirmLabel: SyncTexts.forget,
      cancelLabel: SyncTexts.cancel,
    );
    if (!confirmed || !mounted) return;
    await _say(
      ref.read(counterpartsProvider.notifier).forget(counterpart.instanceId),
    );
  }

  Future<void> _compare() async {
    final controller = ref.read(syncControllerProvider.notifier);
    final dialog = SyncDialog.show(context);
    await controller.preview();
    await dialog;
    if (mounted) await ref.read(counterpartsProvider.notifier).reload();
  }

  Future<void> _say(Future<ServerReason?> request) async {
    final messenger = ScaffoldMessenger.of(context);
    final failure = await request;
    if (failure == null || !messenger.mounted) return;
    messenger
      ..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(serverReasonText(failure))));
  }

  @override
  Widget build(BuildContext context) => switch (ref.watch(peerProvider)) {
    AsyncData(:final value) => _content(value),
    AsyncError() => StateNotice(
      message: SyncTexts.failure,
      icon: Icons.error_outline,
      tone: NoticeTone.error,
      actionLabel: SyncTexts.retry,
      onAction: () => ref.invalidate(peerProvider),
    ),
    _ => Center(
      child: ActivityStatus(
        state: ActivityState.loading,
        label: SyncTexts.loading,
      ),
    ),
  };

  Widget _content(SyncPeer? peer) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Text(SyncTexts.intro),
      const SizedBox(height: AppSpace.s3),
      PeerCard(
        peer: peer,
        onSetUp: () =>
            PeerFormDialog.show(context, onSave: _save, current: peer),
        onRemove: () => _remove(peer!),
        onCompare: _compare,
      ),
      const SizedBox(height: AppSpace.s4),
      switch (ref.watch(counterpartsProvider)) {
        AsyncData(:final value) => CounterpartsList(
          counterparts: value,
          onForget: _forget,
        ),
        _ => const SizedBox.shrink(),
      },
    ],
  );
}
