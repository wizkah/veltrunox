import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// The servers found on the local network, by name and address; choosing one
/// checks it.
class DiscoveredServerList extends StatelessWidget {
  const DiscoveredServerList({
    required this.found,
    required this.onChoose,
    super.key,
  });

  final List<FoundServer> found;
  final void Function(FoundServer server) onChoose;

  @override
  Widget build(BuildContext context) {
    if (found.isEmpty) return Text(SyncTexts.nothingFound);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final server in found)
          ListTile(
            contentPadding: EdgeInsets.zero,
            leading: const Icon(Icons.dns_outlined),
            title: Text(server.name),
            subtitle: Text(
              server.url,
              style: const TextStyle(color: AppColors.textSecondary),
            ),
            trailing: const Icon(Icons.chevron_right),
            onTap: () => onChoose(server),
          ),
      ],
    );
  }
}
