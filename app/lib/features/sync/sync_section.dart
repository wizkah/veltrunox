import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/confirm_dialog.dart';
import '../../shared_ui/server_reason.dart';
import 'counterparts_controller.dart';
import 'counterparts_list.dart';
import 'network_visibility_switch.dart';
import 'peers_controller.dart';
import 'peers_panel.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// The section "Sync" of the settings: the known servers. Every server lists
/// the servers that have synced with it, to forget, and the switch "visible on
/// the network"; the desktop application also lists its peers and removes
/// them. Servers are added and synced with from the sync menu in the top bar.
class SyncSection extends ConsumerStatefulWidget {
  const SyncSection({this.withPeers = false, super.key});

  /// Only the desktop application has peers.
  final bool withPeers;

  @override
  ConsumerState<SyncSection> createState() => _SyncSectionState();
}

class _SyncSectionState extends ConsumerState<SyncSection> {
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
        PeersPanel(onRemove: _remove),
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
