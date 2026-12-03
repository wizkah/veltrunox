import 'package:material_ui/material_ui.dart';

import '../design/tokens/app_colors.dart';
import '../design/tokens/app_geometry.dart';
import 'brand_mark.dart';
import 'version_stamp.dart';
import 'shell_destination.dart';

/// Compact navigation along the top edge (desktop), with the global status
/// area at its end.
class TopNavigation extends StatelessWidget implements PreferredSizeWidget {
  const TopNavigation({
    required this.selected,
    required this.onSelect,
    required this.status,
    this.recordingLoaded = true,
    super.key,
  });

  final ShellDestination selected;
  final ValueChanged<ShellDestination> onSelect;
  final Widget status;
  final bool recordingLoaded;

  @override
  Size get preferredSize => const Size.fromHeight(kToolbarHeight);

  @override
  Widget build(BuildContext context) => AppBar(
    title: Row(
      children: [
        const BrandMark(),
        const SizedBox(width: AppSpace.s6),
        // Where the status area takes much room, the tabs scroll instead of
        // running under it.
        Flexible(
          child: SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: Row(
              children: [
                for (final destination in ShellDestination.values)
                  Padding(
                    padding: const EdgeInsets.only(right: AppSpace.s2),
                    child: _Tab(
                      destination: destination,
                      selected: destination == selected,
                      onTap: destination.needsRecording && !recordingLoaded
                          ? null
                          : () => onSelect(destination),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ],
    ),
    actions: [const VersionStamp(), status],
  );
}

class _Tab extends StatelessWidget {
  const _Tab({
    required this.destination,
    required this.selected,
    required this.onTap,
  });

  final ShellDestination destination;
  final bool selected;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) => TextButton.icon(
    onPressed: onTap,
    icon: Icon(selected ? destination.selectedIcon : destination.icon),
    label: Text(destination.label),
    // The selected tab is outlined in orange on a faint orange tint.
    style:
        TextButton.styleFrom(
          foregroundColor: selected ? AppColors.action : AppColors.textPrimary,
          disabledForegroundColor: AppColors.textSecondary.withValues(
            alpha: 0.4,
          ),
          backgroundColor: selected
              ? AppColors.action.withValues(alpha: 0.12)
              : null,
        ).copyWith(
          // Keyboard focus keeps the theme's focus ring.
          side: selected
              ? WidgetStateProperty.resolveWith(
                  (states) => states.contains(WidgetState.focused)
                      ? const BorderSide(
                          color: AppColors.focus,
                          width: AppSize.focusRingWidth,
                        )
                      : const BorderSide(
                          color: AppColors.action,
                          width: AppSize.borderWidth,
                        ),
                )
              : null,
        ),
  );
}
