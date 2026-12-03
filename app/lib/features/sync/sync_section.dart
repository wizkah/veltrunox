import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/confirm_dialog.dart';
import '../../shared_ui/server_reason.dart';
import 'counterparts_controller.dart';
import 'counterparts_list.dart';
import 'network_visibility_switch.dart';
import 'pair_dialog.dart';
import 'peers_controller.dart';
import 'peers_panel.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// The section "Sync" of the settings: the known servers. Every server lists
/// the servers that have synced with it, to forget, and the switch "visible on
/// the network"; the desktop application also lists its peers, pairs new ones
/// and removes them. Syncs are started from the top bar (the sync menu).
class SyncSection extends ConsumerStatefulWidget {
  const SyncSection({this.withPeers = false, super.key});

  /// Peers are set up only in the desktop application.
  final bool withPeers;

  @override
  ConsumerState<SyncSection> createState() => _SyncSectionState();
}

class _SyncSectionState extends ConsumerState<SyncSection> {
  Future<void> _pair({SyncPeer? again, SyncPeer? changed}) async {
    final done = await PairDialog.show(
      context,
      pairAgain: again,
      changed: changed,
    );
    if (done == null || !mounted) return;
    await ref.read(peersProvider.notifier).reload();
    if (!mounted) return;
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(
            done.trusted
                ? SyncTexts.trusted(done.peer.name)
                : SyncTexts.paired(done.peer.name),
          ),
        ),
      );
  }

  Future<void> _remove(SyncPeer peer) async {
    final confirmed = await ConfirmDialog.ask(
      context,
      title: SyncTexts.removeTitle(peer.name),
      message: SyncTexts.removeMessage,
      confirmLabel: SyncTexts.remove,
      cancelLabel: SyncTexts.cancel,
    );
    if (!confirmed || !mounted) return;
    await _say(ref.read(peersProvider.notifier).remove(peer.id));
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

  Future<void> _say(Future<ServerReason?> request) async {
    final messenger = ScaffoldMessenger.of(context);
    final failure = await request;
    if (failure == null || !messenger.mounted) return;
    messenger
      ..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(serverReasonText(failure))));
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      if (widget.withPeers) ...[
        Text(SyncTexts.intro),
        const SizedBox(height: AppSpace.s3),
        PeersPanel(
          onAdd: _pair,
          onRemove: _remove,
          onPairAgain: (peer) => _pair(again: peer),
          onCompareFingerprint: (peer) => _pair(changed: peer),
        ),
        const SizedBox(height: AppSpace.s4),
      ],
      switch (ref.watch(counterpartsProvider)) {
        AsyncData(:final value) => CounterpartsList(
          counterparts: value,
          onForget: _forget,
        ),
        _ => const SizedBox.shrink(),
      },
      const SizedBox(height: AppSpace.s4),
      const NetworkVisibilitySwitch(),
    ],
  );
}
