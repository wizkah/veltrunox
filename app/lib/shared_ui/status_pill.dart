import 'package:material_ui/material_ui.dart';

import '../design/tokens/app_geometry.dart';

/// A small rounded status in the top bar: an icon and a word in the colour
/// of the state. With [onPressed] it can be clicked for more.
class StatusPill extends StatelessWidget {
  const StatusPill({
    required this.label,
    required this.icon,
    required this.color,
    this.onPressed,
    super.key,
  });

  final String label;
  final IconData icon;
  final Color color;
  final VoidCallback? onPressed;

  @override
  Widget build(BuildContext context) {
    final shape = BorderRadius.circular(AppRadius.pill);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: AppSpace.s2),
      child: Material(
        color: color.withValues(alpha: 0.12),
        shape: RoundedRectangleBorder(
          borderRadius: shape,
          side: BorderSide(color: color.withValues(alpha: 0.6)),
        ),
        child: InkWell(
          borderRadius: shape,
          onTap: onPressed,
          child: Padding(
            padding: const EdgeInsets.symmetric(
              horizontal: AppSpace.s3,
              vertical: AppSpace.s1,
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(icon, size: AppSpace.s4, color: color),
                const SizedBox(width: AppSpace.s2),
                Text(label, style: Theme.of(context).textTheme.labelMedium),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
