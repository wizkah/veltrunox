import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// One known peer in the settings: who it is, where, when it last synced, and
/// "Remove". Whether it can be reached, pairing and syncing are matters of the
/// sync menu in the top bar.
class PeerRow extends StatelessWidget {
  const PeerRow({
    required this.peer,
    required this.onRemove,
    this.running = false,
    super.key,
  });

  final SyncPeer peer;

  /// The sync with this peer is going on.
  final bool running;

  final VoidCallback onRemove;

  @override
  Widget build(BuildContext context) {
    final lastSync = peer.lastSyncMs;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: AppSpace.s2),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Wrap(
                  spacing: AppSpace.s2,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    Text(peer.name),
                    if (peer.allowPlain)
                      Chip(
                        avatar: const Icon(Icons.lock_open, size: 16),
                        label: Text(SyncTexts.unencrypted),
                        visualDensity: VisualDensity.compact,
                      ),
                  ],
                ),
                Text(
                  peer.url,
                  style: const TextStyle(color: AppColors.textSecondary),
                ),
                Text(
                  running
                      ? SyncTexts.syncRunning
                      : lastSync == null
                      ? SyncTexts.neverSynced
                      : SyncTexts.lastSync(lastSync),
                  style: const TextStyle(color: AppColors.textSecondary),
                ),
              ],
            ),
          ),
          const SizedBox(width: AppSpace.s3),
          ActionButton(
            label: SyncTexts.remove,
            icon: Icons.link_off,
            kind: ActionKind.secondary,
            onPressed: running ? null : onRemove,
          ),
        ],
      ),
    );
  }
}
