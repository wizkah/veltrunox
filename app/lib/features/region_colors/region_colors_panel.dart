import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import '../../shared_ui/activity_status.dart';
import '../../shared_ui/server_reason.dart';
import 'region_color_source.dart';
import 'region_colors_controller.dart';
import 'region_colors_editor.dart';
import 'region_colors_texts.dart';

/// The terms and colours of regions on this server, to edit. A section of the
/// settings for those who manage recordings.
class RegionColorsPanel extends ConsumerWidget {
  const RegionColorsPanel({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) =>
      switch (ref.watch(regionColorsProvider)) {
        AsyncData(:final value) => RegionColorsEditor(
          initial: value,
          onSave: (terms) async {
            try {
              await ref.read(regionColorsProvider.notifier).save(terms);
              return null;
            } on RegionColorsFailure catch (failure) {
              return serverReasonText(failure.reason);
            }
          },
        ),
        AsyncError() => Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(RegionColorsTexts.failure),
            const SizedBox(height: AppSpace.s3),
            ActionButton(
              label: RegionColorsTexts.retry,
              onPressed: () => ref.invalidate(regionColorsProvider),
            ),
          ],
        ),
        _ => ActivityStatus(
          state: ActivityState.loading,
          label: RegionColorsTexts.loading,
        ),
      };
}
