import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../shared_ui/activity_status.dart';
import '../../shared_ui/state_notice.dart';
import 'peer_row.dart';
import 'peers_controller.dart';
import 'sync_controller.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// The known peers of the desktop application, each with "Remove". Servers
/// are added and synced with from the sync menu in the top bar.
class PeersPanel extends ConsumerWidget {
  const PeersPanel({required this.onRemove, super.key});

  final void Function(SyncPeer peer) onRemove;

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
                  running: syncBusy && activePeer == peer.id,
                  onRemove: () => onRemove(peer),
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
      ],
    );
  }
}
