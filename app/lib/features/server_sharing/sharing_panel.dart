import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/activity_status.dart';
import 'sharing_addresses.dart';
import 'sharing_controller.dart';
import 'sharing_form.dart';
import 'sharing_models.dart';
import 'sharing_texts.dart';

/// The server that comes with the application. A section of the settings.
class SharingPanel extends ConsumerWidget {
  const SharingPanel({this.onManageUsers, super.key});

  /// Turns to users and guest access; `null` where this person may not.
  final VoidCallback? onManageUsers;

  @override
  Widget build(BuildContext context, WidgetRef ref) =>
      switch (ref.watch(sharingProvider)) {
        AsyncData(:final value) => _content(context, ref, value),
        AsyncError() => Text(SharingTexts.failure),
        _ => ActivityStatus(
          state: ActivityState.loading,
          label: SharingTexts.loading,
        ),
      };

  Widget _content(BuildContext context, WidgetRef ref, SharingStatus status) =>
      Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (status.problem case final problem?) ...[
            Semantics(
              liveRegion: true,
              child: Text(
                SharingTexts.problem(problem),
                style: TextStyle(color: Theme.of(context).colorScheme.error),
              ),
            ),
            // Turns to the users; with one there, switching on succeeds.
            if (problem is NoAccessYet && onManageUsers != null)
              ActionButton(
                label: SharingTexts.manageUsers,
                onPressed: onManageUsers,
              ),
            const SizedBox(height: AppSpace.s3),
          ],
          SharingForm(
            settings: status.settings,
            onApply: ref.read(sharingProvider.notifier).apply,
          ),
          if (status.addresses.isNotEmpty) ...[
            const SizedBox(height: AppSpace.s4),
            SharingAddresses(addresses: status.addresses),
          ],
          if (!status.hasWebApp) Text(SharingTexts.noWebApp),
        ],
      );
}
