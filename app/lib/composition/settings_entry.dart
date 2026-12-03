import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../features/access/access_controller.dart';
import '../features/mixer/mixer_texts.dart';
import '../features/models/graphics_card_panel.dart';
import '../features/models/models_controller.dart';
import '../features/models/models_panel.dart';
import '../features/models/models_texts.dart';
import '../features/server_sharing/sharing_controller.dart';
import '../features/server_sharing/sharing_panel.dart';
import '../features/server_sharing/sharing_texts.dart';
import '../features/sync/sync_section.dart';
import '../features/sync/sync_texts.dart';
import '../features/users/users_dialog.dart';
import 'settings_button.dart';
import 'settings_dialog.dart';

/// The way into the settings with what this person can set here: the server of
/// the application, the graphics card and the models of the analysis. Nothing
/// without any of them.
class SettingsEntry extends ConsumerWidget {
  const SettingsEntry({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final server = ref.watch(sharingSourceProvider) != null;
    final mayManage = ref.watch(rightsProvider)?.canManageModels ?? false;
    final maySync = ref.watch(rightsProvider)?.canSyncLibrary ?? false;
    final models = ref.watch(modelsOfferedProvider(mayManage)).value ?? false;
    final card =
        ref.watch(graphicsCardOfferedProvider(mayManage)).value ?? false;
    if (!server && !models && !card && !maySync) return const SizedBox.shrink();
    return SettingsButton(
      onPressed: () => SettingsDialog.show(
        context,
        sections: [
          if (server)
            (
              title: SharingTexts.title,
              content: SharingPanel(
                onManageUsers: () => UsersDialog.show(context),
              ),
            ),
          if (card)
            (
              title: ModelsTexts.graphicsCardTitle,
              content: const GraphicsCardPanel(),
            ),
          if (maySync)
            (title: SyncTexts.title, content: SyncSection(withPeers: server)),
          if (models)
            (
              title: ModelsTexts.title,
              // A model is called as in the menu of "Split".
              content: const ModelsPanel(nameOf: MixerTexts.modelName),
            ),
        ],
      ),
    );
  }
}
