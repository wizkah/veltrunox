import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/server_reason.dart';
import 'player_controller.dart';
import 'player_texts.dart';

/// Says that the server is still making the loaded recording ready to play,
/// or that it could not. Nothing otherwise.
class AudioPreparationBanner extends ConsumerWidget {
  const AudioPreparationBanner({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final preparation = ref.watch(audioPreparationProvider).value;
    final loaded = ref.watch(
      playerStateProvider.select((state) => state.value?.recordingId),
    );
    final percent = preparation?.percent;
    final failure = preparation?.failure;
    if (preparation == null ||
        preparation.recordingId != loaded ||
        (percent == null && failure == null)) {
      return const SizedBox.shrink();
    }
    final color = failure == null ? AppColors.accent : AppColors.error;
    return Semantics(
      liveRegion: true,
      child: Material(
        color: AppColors.surfaceRaised,
        shape: Border(
          bottom: BorderSide(color: color, width: AppSize.borderWidth),
        ),
        child: Padding(
          padding: const EdgeInsets.symmetric(
            horizontal: AppSpace.s4,
            vertical: AppSpace.s2,
          ),
          child: Row(
            children: [
              Icon(
                failure == null ? Icons.hourglass_top : Icons.error_outline,
                color: color,
              ),
              const SizedBox(width: AppSpace.s3),
              Expanded(
                child: Text(
                  failure == null
                      ? PlayerTexts.preparingAudio(percent!)
                      : serverReasonText(ServerReason(failure)),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
