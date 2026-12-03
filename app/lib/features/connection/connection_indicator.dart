import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../shared_ui/status_pill.dart';
import 'connection_controller.dart';
import 'connection_status.dart';
import 'connection_texts.dart';

/// Small status display for the shell's status area.
class ConnectionIndicator extends ConsumerWidget {
  const ConnectionIndicator({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final status = ref
        .watch(connectionStatusProvider)
        .maybeWhen(
          data: (status) => status,
          orElse: () => ConnectionStatus.disconnected,
        );
    return StatusPill(
      label: _label(status),
      icon: _icon(status),
      color: _color(status),
    );
  }

  static IconData _icon(ConnectionStatus status) => switch (status) {
    ConnectionStatus.connecting => Icons.sync,
    ConnectionStatus.connected => Icons.signal_cellular_alt,
    ConnectionStatus.disconnected => Icons.cloud_off,
  };

  static Color _color(ConnectionStatus status) => switch (status) {
    ConnectionStatus.connecting => AppColors.warning,
    ConnectionStatus.connected => AppColors.success,
    ConnectionStatus.disconnected => AppColors.error,
  };

  static String _label(ConnectionStatus status) => switch (status) {
    ConnectionStatus.connecting => ConnectionTexts.connecting,
    ConnectionStatus.connected => ConnectionTexts.connected,
    ConnectionStatus.disconnected => ConnectionTexts.disconnected,
  };
}
