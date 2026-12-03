import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/status_pill.dart';
import 'address_qr_dialog.dart';
import 'sharing_controller.dart';
import 'sharing_models.dart';
import 'sharing_texts.dart';

/// Whether the application's own server is on the network, for the top bar of
/// the desktop application. A click shows its addresses as QR codes, or why
/// it is off.
class ServerIndicator extends ConsumerWidget {
  const ServerIndicator({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final status = ref.watch(sharingProvider);
    final (label, icon, color) = switch (status) {
      AsyncData(:final value) when value.addresses.isNotEmpty => (
        SharingTexts.running,
        Icons.wifi_tethering,
        AppColors.success,
      ),
      AsyncData(:final value) when value.problem != null => (
        SharingTexts.serverTrouble,
        Icons.portable_wifi_off,
        AppColors.error,
      ),
      AsyncData() => (
        SharingTexts.stopped,
        Icons.portable_wifi_off,
        AppColors.textSecondary,
      ),
      AsyncError() => (
        SharingTexts.serverTrouble,
        Icons.portable_wifi_off,
        AppColors.error,
      ),
      _ => (SharingTexts.starting, Icons.sync, AppColors.warning),
    };
    return StatusPill(
      label: label,
      icon: icon,
      color: color,
      onPressed: switch (status) {
        AsyncData(:final value) => () => _open(context, value),
        _ => null,
      },
    );
  }

  static Future<void> _open(BuildContext context, SharingStatus status) {
    if (status.addresses.isNotEmpty) {
      return AddressQrDialog.show(context, status.addresses);
    }
    return showDialog<void>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(SharingTexts.stopped),
        content: Text(
          status.problem == null
              ? SharingTexts.stoppedHint
              : SharingTexts.problem(status.problem!),
        ),
        actions: [
          ActionButton(
            label: SharingTexts.close,
            onPressed: () => Navigator.of(context).pop(),
          ),
        ],
      ),
    );
  }
}
