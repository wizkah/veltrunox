import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../design/tokens/app_geometry.dart';
import '../features/access/access_controller.dart';
import '../features/mixer/mixer_texts.dart';
import '../features/models/graphics_card_panel.dart';
import '../features/models/models_controller.dart';
import '../features/models/models_panel.dart';
import '../features/models/models_texts.dart';
import '../features/region_colors/region_color_source.dart';
import '../features/region_colors/region_colors_panel.dart';
import '../features/region_colors/region_colors_texts.dart';
import '../features/server_sharing/sharing_controller.dart';
import '../features/server_sharing/sharing_panel.dart';
import '../features/server_sharing/sharing_texts.dart';
import '../features/sync/sync_section.dart';
import '../features/sync/sync_texts.dart';
import '../features/users/users_panel.dart';
import '../features/users/users_texts.dart';
import 'settings_button.dart';
import 'settings_dialog.dart';

/// The way into the settings with what this person can set here, one tab
/// each: the server of the application, the users, the known servers of the
/// sync, the analysis (graphics card and models) and the colours of regions.
/// Nothing without any of them.
class SettingsEntry extends ConsumerWidget {
  const SettingsEntry({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final rights = ref.watch(rightsProvider);
    final server = ref.watch(sharingSourceProvider) != null;
    final mayManage = rights?.canManageModels ?? false;
    final users = rights?.canManageUsers ?? false;
    final maySync = rights?.canSyncLibrary ?? false;
    final colors =
        (rights?.canManageRecordings ?? false) &&
        ref.watch(regionColorSourceProvider) != null;
    final models = ref.watch(modelsOfferedProvider(mayManage)).value ?? false;
    final card =
        ref.watch(graphicsCardOfferedProvider(mayManage)).value ?? false;
    final sections = <SettingsSection>[
      if (server)
        (
          title: SharingTexts.title,
          icon: Icons.wifi_tethering,
          content: Builder(
            builder: (inner) => SharingPanel(
              onManageUsers: users
                  ? () => SettingsDialog.select(inner, UsersTexts.title)
                  : null,
            ),
          ),
        ),
      if (users)
        (
          title: UsersTexts.title,
          icon: Icons.group_outlined,
          content: const UsersPanel(),
        ),
      if (maySync)
        (
          title: SyncTexts.title,
          icon: Icons.sync,
          content: SyncSection(withPeers: server),
        ),
      if (card || models)
        (
          title: ModelsTexts.analysisTitle,
          icon: Icons.memory,
          content: _Analysis(card: card, models: models),
        ),
      if (colors)
        (
          title: RegionColorsTexts.title,
          icon: Icons.palette_outlined,
          content: const RegionColorsPanel(),
        ),
    ];
    if (sections.isEmpty) return const SizedBox.shrink();
    return SettingsButton(
      onPressed: () => SettingsDialog.show(context, sections: sections),
    );
  }
}

/// The graphics card and the models of the analysis, one below the other.
class _Analysis extends StatelessWidget {
  const _Analysis({required this.card, required this.models});

  final bool card;
  final bool models;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      if (card) ...[
        _Heading(ModelsTexts.graphicsCardTitle),
        const GraphicsCardPanel(),
        const SizedBox(height: AppSpace.s6),
      ],
      if (models) ...[
        _Heading(ModelsTexts.title),
        // A model is called as in the menu of "Split".
        const ModelsPanel(nameOf: MixerTexts.modelName),
      ],
    ],
  );
}

class _Heading extends StatelessWidget {
  const _Heading(this.text);

  final String text;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(bottom: AppSpace.s3),
    child: Semantics(
      header: true,
      child: Text(text, style: Theme.of(context).textTheme.titleSmall),
    ),
  );
}
