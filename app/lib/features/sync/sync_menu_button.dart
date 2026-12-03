import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../shared_ui/server_reason.dart';
import 'counterparts_controller.dart';
import 'peers_controller.dart';
import 'sync_controller.dart';
import 'sync_dialog.dart';
import 'sync_models.dart';
import 'sync_source.dart';
import 'sync_texts.dart';

/// The way to a sync in the top bar of the desktop application: a menu of the
/// paired servers, each checked as the menu opens; a ready one starts the
/// sync. A sync that runs or waits in its preview is shown again instead of
/// the menu; the report of an ended one is not, so that the menu stays
/// reachable.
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
    if (mounted) _menu.open();
  }

  Future<void> _compare(SyncPeer peer) async {
    final dialog = SyncDialog.show(context);
    await ref.read(syncControllerProvider.notifier).preview(peer.id);
    await _follow(dialog);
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
            _PeerItem(peer: peer, onCompare: () => _compare(peer)),
        ],
        AsyncError() => [
          MenuItemButton(onPressed: null, child: Text(SyncTexts.failure)),
        ],
        _ => [MenuItemButton(onPressed: null, child: Text(SyncTexts.loading))],
      },
    ],
    builder: (context, menu, _) => IconButton(
      tooltip: SyncTexts.menu,
      icon: const Icon(Icons.sync),
      onPressed: _press,
    ),
  );
}

/// One paired server in the menu with how it answered its check; only a ready
/// one can be chosen.
class _PeerItem extends ConsumerWidget {
  const _PeerItem({required this.peer, required this.onCompare});

  final SyncPeer peer;
  final VoidCallback onCompare;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final check = ref.watch(peerCheckProvider(peer.id));
    final ready = check.value?.condition == PeerCondition.ready;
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
    return MenuItemButton(
      leadingIcon: Icon(
        Icons.dns_outlined,
        color: ready ? AppColors.success : AppColors.textSecondary,
      ),
      onPressed: ready ? onCompare : null,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 320),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(peer.name),
            Text(
              state,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ],
        ),
      ),
    );
  }
}
