import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/server_reason.dart';
import 'sync_models.dart';
import 'sync_source.dart';
import 'sync_texts.dart';

/// One peer: who it is, how it can be used now and what can be done with it.
class PeerRow extends StatelessWidget {
  const PeerRow({
    required this.peer,
    required this.check,
    required this.onCompare,
    required this.onRemove,
    required this.onPairAgain,
    required this.onCompareFingerprint,
    required this.onCheckAgain,
    this.running = false,
    this.syncBusy = false,
    super.key,
  });

  final SyncPeer peer;

  /// How it answered its check.
  final AsyncValue<PeerCheck> check;

  /// The sync with this peer is going on.
  final bool running;

  /// Some sync is going on, so none can be started.
  final bool syncBusy;

  final VoidCallback onCompare;
  final VoidCallback onRemove;
  final VoidCallback onPairAgain;
  final VoidCallback onCompareFingerprint;
  final VoidCallback onCheckAgain;

  PeerCondition? get _condition => check.value?.condition;

  @override
  Widget build(BuildContext context) {
    final condition = _condition;
    final lastSync = peer.lastSyncMs;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: AppSpace.s2),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Wrap(
            spacing: AppSpace.s2,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              Text(peer.name, style: Theme.of(context).textTheme.titleSmall),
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
            lastSync == null
                ? SyncTexts.neverSynced
                : SyncTexts.lastSync(lastSync),
            style: const TextStyle(color: AppColors.textSecondary),
          ),
          const SizedBox(height: AppSpace.s1),
          _state(),
          const SizedBox(height: AppSpace.s2),
          Wrap(
            spacing: AppSpace.s3,
            runSpacing: AppSpace.s2,
            children: [
              ActionButton(
                label: SyncTexts.compare,
                icon: Icons.sync,
                loading: running,
                onPressed: condition == PeerCondition.ready && !syncBusy
                    ? onCompare
                    : null,
              ),
              if (condition == PeerCondition.pairAgain)
                ActionButton(
                  label: SyncTexts.pairAgain,
                  icon: Icons.link,
                  kind: ActionKind.secondary,
                  onPressed: onPairAgain,
                ),
              if (condition == PeerCondition.certificateChanged)
                ActionButton(
                  label: SyncTexts.compareFingerprint,
                  icon: Icons.fingerprint,
                  kind: ActionKind.secondary,
                  onPressed: onCompareFingerprint,
                ),
              if (check.hasError || condition == PeerCondition.unreachable)
                ActionButton(
                  label: SyncTexts.checkAgain,
                  kind: ActionKind.secondary,
                  onPressed: onCheckAgain,
                ),
              ActionButton(
                label: SyncTexts.remove,
                icon: Icons.link_off,
                kind: ActionKind.secondary,
                onPressed: running ? null : onRemove,
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _state() {
    if (running) return Text(SyncTexts.syncRunning);
    return switch (check) {
      AsyncData(:final value) => Text(
        SyncTexts.condition(value.condition, value.detail),
        style: TextStyle(
          color: value.condition == PeerCondition.ready
              ? AppColors.success
              : AppColors.warning,
        ),
      ),
      AsyncError(:final error) => Text(
        error is SyncFailure
            ? serverReasonText(error.reason)
            : SyncTexts.condition(PeerCondition.unreachable, '$error'),
        style: const TextStyle(color: AppColors.error),
      ),
      _ => Text(
        SyncTexts.checkingPeer,
        style: const TextStyle(color: AppColors.textSecondary),
      ),
    };
  }
}
