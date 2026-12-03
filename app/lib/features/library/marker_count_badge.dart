import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../design/tokens/app_typography.dart';
import 'library_texts.dart';

/// How many labels and regions a recording has.
class MarkerCountBadge extends StatelessWidget {
  const MarkerCountBadge({required this.count, super.key});

  final int count;

  @override
  Widget build(BuildContext context) => Row(
    mainAxisSize: MainAxisSize.min,
    children: [
      const Icon(
        Icons.bookmark_border,
        size: AppTypography.sizeSection,
        color: AppColors.accentSoft,
      ),
      const SizedBox(width: AppSpace.s1),
      Text(
        LibraryTexts.markerCount(count),
        style: const TextStyle(
          color: AppColors.textSecondary,
          fontSize: AppTypography.sizeSmall,
        ),
      ),
    ],
  );
}
