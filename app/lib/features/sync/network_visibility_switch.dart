import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/server_reason.dart';
import 'fingerprint_text.dart';
import 'sync_models.dart';
import 'sync_texts.dart';
import 'visibility_controller.dart';

/// The switch "visible on the network" and the fingerprint of this server, to
/// be compared by a person who pairs with it.
class NetworkVisibilitySwitch extends ConsumerWidget {
  const NetworkVisibilitySwitch({super.key});

  Future<void> _set(BuildContext context, WidgetRef ref, bool visible) async {
    final messenger = ScaffoldMessenger.maybeOf(context);
    final failure = await ref.read(visibilityProvider.notifier).set(visible);
    if (failure == null || messenger == null || !messenger.mounted) return;
    messenger
      ..hideCurrentSnackBar()
      ..showSnackBar(SnackBar(content: Text(serverReasonText(failure))));
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) =>
      switch (ref.watch(visibilityProvider)) {
        AsyncData(:final value) => _content(context, ref, value),
        _ => const SizedBox.shrink(),
      };

  Widget _content(
    BuildContext context,
    WidgetRef ref,
    NetworkVisibility visibility,
  ) {
    final fingerprint = visibility.fingerprint;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          value: visibility.visible,
          title: Text(SyncTexts.visible),
          subtitle: Text(
            visibility.visible && !visibility.announced
                ? '${SyncTexts.visibleHint}\n${SyncTexts.notAnnounced}'
                : SyncTexts.visibleHint,
          ),
          onChanged: (visible) => _set(context, ref, visible),
        ),
        if (fingerprint != null) ...[
          const SizedBox(height: AppSpace.s2),
          Text(
            SyncTexts.ownFingerprint,
            style: const TextStyle(color: AppColors.textSecondary),
          ),
          FingerprintText(fingerprint),
        ],
      ],
    );
  }
}
