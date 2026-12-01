import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// The other server: who it is, and what can be done with it.
class PeerCard extends StatelessWidget {
  const PeerCard({
    required this.peer,
    required this.onSetUp,
    required this.onRemove,
    required this.onCompare,
    super.key,
  });

  /// `null` before one is set up.
  final SyncPeer? peer;
  final VoidCallback onSetUp;
  final VoidCallback onRemove;
  final VoidCallback onCompare;

  @override
  Widget build(BuildContext context) {
    final peer = this.peer;
    if (peer == null) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(SyncTexts.noPeer),
          const SizedBox(height: AppSpace.s3),
          ActionButton(
            label: SyncTexts.setUp,
            icon: Icons.add_link,
            onPressed: onSetUp,
          ),
        ],
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(peer.name, style: Theme.of(context).textTheme.titleSmall),
        Text(
          SyncTexts.peerAddress(peer.url),
          style: const TextStyle(color: AppColors.textSecondary),
        ),
        if (peer.hasCertificate)
          Text(
            SyncTexts.withCertificate,
            style: const TextStyle(color: AppColors.textSecondary),
          ),
        const SizedBox(height: AppSpace.s3),
        Wrap(
          spacing: AppSpace.s3,
          runSpacing: AppSpace.s2,
          children: [
            ActionButton(
              label: SyncTexts.compare,
              icon: Icons.sync,
              onPressed: onCompare,
            ),
            ActionButton(
              label: SyncTexts.change,
              kind: ActionKind.secondary,
              onPressed: onSetUp,
            ),
            ActionButton(
              label: SyncTexts.remove,
              icon: Icons.link_off,
              kind: ActionKind.secondary,
              onPressed: onRemove,
            ),
          ],
        ),
      ],
    );
  }
}
