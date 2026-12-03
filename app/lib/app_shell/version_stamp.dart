import 'package:material_ui/material_ui.dart';

import '../design/tokens/app_colors.dart';
import '../design/tokens/app_geometry.dart';

/// The version of this app: the build name, taken from the release tag in
/// release builds and from `pubspec.yaml` otherwise; empty in tests.
const _version = String.fromEnvironment('FLUTTER_BUILD_NAME');

/// When this app was built, as set by the web build script; empty in other
/// builds.
const _builtAt = String.fromEnvironment('BUILD_TIME');

/// The version in the title bar, with the build time where the build gives
/// one, to tell which build a browser shows.
class VersionStamp extends StatelessWidget {
  const VersionStamp({super.key});

  /// The words shown, or empty if the build tells neither.
  static String get text => [
    if (_version.isNotEmpty) 'v$_version',
    if (_builtAt.isNotEmpty) 'Build $_builtAt',
  ].join(' · ');

  @override
  Widget build(BuildContext context) => text.isEmpty
      ? const SizedBox.shrink()
      : Padding(
          padding: const EdgeInsets.only(right: AppSpace.s2),
          child: Center(
            child: Text(
              text,
              style: Theme.of(context).textTheme.labelSmall?.copyWith(
                color: AppColors.textPrimary.withValues(alpha: 0.6),
              ),
            ),
          ),
        );
}
