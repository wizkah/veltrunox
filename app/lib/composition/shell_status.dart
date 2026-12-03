import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../features/access/access_controller.dart';
import '../features/access/account_menu.dart';
import '../features/connection/connection_indicator.dart';
import '../features/language/language_menu.dart';
import '../features/own_password/own_password_dialog.dart';
import '../features/server_sharing/server_indicator.dart';
import '../features/server_sharing/sharing_controller.dart';
import '../features/sync/sync_menu_button.dart';
import '../features/tokens/tokens_dialog.dart';
import 'settings_entry.dart';

/// The global status area of the shell: the state of the server, the way to a
/// sync, the language, the settings and the person's menu.
/// The desktop application carries its server, so it shows whether that server
/// is on the network instead of the connection to it; syncs start there too.
/// The menu opens the API tokens and the change of the own password, which
/// the features do not know about each other.
class ShellStatus extends ConsumerWidget {
  const ShellStatus({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final desktop = ref.watch(sharingSourceProvider) != null;
    final maySync = ref.watch(rightsProvider)?.canSyncLibrary ?? false;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        if (desktop) const ServerIndicator() else const ConnectionIndicator(),
        if (desktop && maySync) const SyncMenuButton(),
        const LanguageMenu(),
        const SettingsEntry(),
        AccountMenu(
          onManageTokens: () => TokensDialog.show(context),
          onChangePassword: () => _changePassword(context, ref),
        ),
      ],
    );
  }

  /// A changed password ended the sign-in on the server; the app goes back to
  /// the sign-in screen.
  Future<void> _changePassword(BuildContext context, WidgetRef ref) async {
    final changed = await OwnPasswordDialog.show(context);
    if (!changed) return;
    await ref.read(accessControllerProvider.notifier).ownPasswordChanged();
  }
}
