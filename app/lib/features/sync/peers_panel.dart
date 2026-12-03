import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/activity_status.dart';
import '../../shared_ui/state_notice.dart';
import 'peer_row.dart';
import 'peers_controller.dart';
import 'sync_controller.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// The peers of the desktop application, each with its state and actions, and
/// the way to add a server.
class PeersPanel extends ConsumerWidget {
  const PeersPanel({
    required this.onAdd,
    required this.onCompare,
    required this.onRemove,
    required this.onPairAgain,
    required this.onCompareFingerprint,
    super.key,
  });

  final VoidCallback onAdd;
  final void Function(SyncPeer peer) onCompare;
  final void Function(SyncPeer peer) onRemove;
  final void Function(SyncPeer peer) onPairAgain;
  final void Function(SyncPeer peer) onCompareFingerprint;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final sync = ref.watch(syncControllerProvider);
    final syncBusy = sync is SyncReading || sync is SyncRunning;
    final activePeer = ref.read(syncControllerProvider.notifier).peerId;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: Text(
            SyncTexts.peersTitle,
            style: Theme.of(context).textTheme.titleSmall,
          ),
        ),
        switch (ref.watch(peersProvider)) {
          AsyncData(:final value) => Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (value.isEmpty) Text(SyncTexts.noPeers),
              for (final peer in value)
                PeerRow(
                  peer: peer,
                  check: ref.watch(peerCheckProvider(peer.id)),
                  running: syncBusy && activePeer == peer.id,
                  syncBusy: syncBusy,
                  onCompare: () => onCompare(peer),
                  onRemove: () => onRemove(peer),
                  onPairAgain: () => onPairAgain(peer),
                  onCompareFingerprint: () => onCompareFingerprint(peer),
                  onCheckAgain: () =>
                      ref.invalidate(peerCheckProvider(peer.id)),
                ),
            ],
          ),
          AsyncError() => StateNotice(
            message: SyncTexts.failure,
            icon: Icons.error_outline,
            tone: NoticeTone.error,
            actionLabel: SyncTexts.retry,
            onAction: () => ref.invalidate(peersProvider),
          ),
          _ => ActivityStatus(
            state: ActivityState.loading,
            label: SyncTexts.loading,
          ),
        },
        const SizedBox(height: AppSpace.s3),
        Align(
          alignment: Alignment.centerLeft,
          child: ActionButton(
            label: SyncTexts.addServer,
            icon: Icons.add_link,
            onPressed: onAdd,
          ),
        ),
      ],
    );
  }
}
