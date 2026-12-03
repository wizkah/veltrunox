import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../shared_ui/server_reason.dart';
import 'counterparts_controller.dart';
import 'pair_dialog.dart';
import 'peers_controller.dart';
import 'sync_controller.dart';
import 'sync_dialog.dart';
import 'sync_models.dart';
import 'sync_source.dart';
import 'sync_texts.dart';

/// The way to a sync in the top bar of the desktop application: a menu of the
/// paired servers, each checked as the menu opens, and "Add server". A ready
/// server starts the sync; one that must be paired again or whose authority
/// changed opens the pairing for that. A sync that runs or waits in its
/// preview is shown again instead of the menu; the report of an ended one is
/// not, so that the menu stays reachable.
class SyncMenuButton extends ConsumerStatefulWidget {
  const SyncMenuButton({super.key});

  @override
  ConsumerState<SyncMenuButton> createState() => _SyncMenuButtonState();
}

class _SyncMenuButtonState extends ConsumerState<SyncMenuButton> {
  final _menu = MenuController();

  Future<void> _press() async {
    if (_menu.isOpen) return _menu.close();
    final controller = ref.read(syncControllerProvider.notifier);
    await controller.resume(finished: false);
    if (!mounted) return;
    if (ref.read(syncControllerProvider) is! SyncIdle) {
      await _follow(SyncDialog.show(context));
      return;
    }
    await ref.read(peersProvider.notifier).reload();
    if (!mounted) return;
    // Every opening asks the peers again.
    ref.invalidate(peerCheckProvider);
    _menu.open();
  }

  Future<void> _compare(SyncPeer peer) async {
    final dialog = SyncDialog.show(context);
    await ref.read(syncControllerProvider.notifier).preview(peer.id);
    await _follow(dialog);
  }

  /// Adds a server, pairs one again or compares its changed authority.
  Future<void> _pair({SyncPeer? again, SyncPeer? changed}) async {
    final done = await PairDialog.show(
      context,
      pairAgain: again,
      changed: changed,
    );
    if (done == null || !mounted) return;
    await ref.read(peersProvider.notifier).reload();
    if (!mounted) return;
    ScaffoldMessenger.maybeOf(context)
      ?..hideCurrentSnackBar()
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

  /// Once the dialog is closed, the lists of the settings show the new state.
  Future<void> _follow(Future<void> dialog) async {
    await dialog;
    if (!mounted) return;
    await ref.read(counterpartsProvider.notifier).reload();
    if (mounted) await ref.read(peersProvider.notifier).reload();
  }

  @override
  Widget build(BuildContext context) => MenuAnchor(
    controller: _menu,
    menuChildren: [
      MenuItemButton(
        onPressed: null,
        child: Text(
          SyncTexts.menuTitle,
          style: Theme.of(context).textTheme.labelMedium,
        ),
      ),
      ...switch (ref.watch(peersProvider)) {
        AsyncData(:final value) when value.isEmpty => [
          MenuItemButton(onPressed: null, child: Text(SyncTexts.noPeers)),
        ],
        AsyncData(:final value) => [
          for (final peer in value)
            _PeerItem(
              peer: peer,
              onCompare: () => _compare(peer),
              onPairAgain: () => _pair(again: peer),
              onCompareFingerprint: () => _pair(changed: peer),
            ),
        ],
        AsyncError() => [
          MenuItemButton(onPressed: null, child: Text(SyncTexts.failure)),
        ],
        _ => [MenuItemButton(onPressed: null, child: Text(SyncTexts.loading))],
      },
      const Divider(height: 1),
      MenuItemButton(
        leadingIcon: const Icon(Icons.add_link),
        onPressed: _pair,
        child: Text(SyncTexts.addServer),
      ),
    ],
    builder: (context, menu, _) => IconButton(
      tooltip: SyncTexts.menu,
      icon: const Icon(Icons.sync),
      onPressed: _press,
    ),
  );
}

/// One paired server in the menu with how it answered its check. A ready one
/// starts the sync; "pair again" and a changed authority lead to their fix;
/// any other state cannot be chosen.
class _PeerItem extends ConsumerWidget {
  const _PeerItem({
    required this.peer,
    required this.onCompare,
    required this.onPairAgain,
    required this.onCompareFingerprint,
  });

  final SyncPeer peer;
  final VoidCallback onCompare;
  final VoidCallback onPairAgain;
  final VoidCallback onCompareFingerprint;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final check = ref.watch(peerCheckProvider(peer.id));
    final condition = check.value?.condition;
    final state = switch (check) {
      AsyncData(:final value) => SyncTexts.condition(
        value.condition,
        value.detail,
      ),
      AsyncError(:final error) =>
        error is SyncFailure
            ? serverReasonText(error.reason)
            : SyncTexts.condition(PeerCondition.unreachable, '$error'),
      _ => SyncTexts.checkingPeer,
    };
    final action = switch (condition) {
      PeerCondition.ready => onCompare,
      PeerCondition.pairAgain => onPairAgain,
      PeerCondition.certificateChanged => onCompareFingerprint,
      _ => null,
    };
    return MenuItemButton(
      leadingIcon: Icon(
        Icons.dns_outlined,
        color: switch (condition) {
          PeerCondition.ready => AppColors.success,
          null => AppColors.textSecondary,
          _ => AppColors.warning,
        },
      ),
      onPressed: action,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 320),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(peer.name),
            Text(
              switch (condition) {
                PeerCondition.pairAgain => '$state · ${SyncTexts.pairAgain}',
                PeerCondition.certificateChanged =>
                  '$state · ${SyncTexts.compareFingerprint}',
                _ => state,
              },
              maxLines: 3,
              overflow: TextOverflow.ellipsis,
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ],
        ),
      ),
    );
  }
}
