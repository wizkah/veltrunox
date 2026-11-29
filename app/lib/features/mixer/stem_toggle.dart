import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';

/// The solo or mute button of a stem. Without [onChanged] it takes no input.
class StemToggle extends StatelessWidget {
  const StemToggle({
    required this.letter,
    required this.label,
    required this.selected,
    required this.color,
    required this.onChanged,
    this.width = AppSize.touchTarget,
    super.key,
  });

  final String letter;
  final String label;
  final bool selected;
  final Color color;
  final ValueChanged<bool>? onChanged;

  /// Width of the touch area; its height is always a full touch target.
  final double width;

  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    toggled: selected,
    enabled: onChanged != null,
    label: label,
    excludeSemantics: true,
    onTap: onChanged == null ? null : () => onChanged!(!selected),
    child: Tooltip(
      message: label,
      child: InkWell(
        borderRadius: BorderRadius.circular(AppRadius.small),
        onTap: onChanged == null ? null : () => onChanged!(!selected),
        child: SizedBox(
          width: width,
          height: AppSize.touchTarget,
          child: Center(
            child: Container(
              width: 28,
              height: 28,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                color: selected ? color : null,
                border: Border.all(color: selected ? color : AppColors.border),
                borderRadius: BorderRadius.circular(AppRadius.small),
              ),
              child: Text(
                letter,
                style: TextStyle(
                  fontWeight: FontWeight.w700,
                  color: selected
                      ? AppColors.onAction
                      : AppColors.textSecondary,
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  );
}
