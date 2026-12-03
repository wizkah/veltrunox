import 'package:material_ui/material_ui.dart';

import 'bottom_navigation.dart';
import 'version_stamp.dart';
import 'shell_destination.dart';
import 'shell_layout.dart';
import 'brand_mark.dart';
import 'side_navigation.dart';
import 'top_navigation.dart';

/// The frame around the screens: navigation and the global status area. It
/// knows no feature; what it frames is passed in.
class AppShell extends StatelessWidget {
  const AppShell({
    required this.destination,
    required this.onSelect,
    required this.status,
    required this.body,
    this.transport,
    this.recordingLoaded = true,
    super.key,
  });

  final ShellDestination destination;
  final ValueChanged<ShellDestination> onSelect;

  /// Global status (connection), always visible.
  final Widget status;
  final Widget body;

  /// The playback bar of every page: above the body, on a phone above the
  /// bottom navigation.
  final Widget? transport;

  /// Without one, the places that show it cannot be chosen.
  final bool recordingLoaded;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, constraints) =>
        switch (ShellLayout.forWidth(constraints.maxWidth)) {
          ShellLayout.mobile => _mobile(),
          ShellLayout.tablet => _tablet(),
          ShellLayout.desktop => _desktop(),
        },
  );

  Widget _mobile() => Scaffold(
    // No room for the build time on a phone.
    appBar: AppBar(title: const BrandMark(), actions: [status]),
    body: body,
    bottomNavigationBar: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        ?transport,
        BottomNavigation(
          selected: destination,
          onSelect: onSelect,
          recordingLoaded: recordingLoaded,
        ),
      ],
    ),
  );

  Widget _tablet() => Scaffold(
    appBar: AppBar(
      title: const BrandMark(),
      actions: [const VersionStamp(), status],
    ),
    body: Row(
      children: [
        SideNavigation(
          selected: destination,
          onSelect: onSelect,
          recordingLoaded: recordingLoaded,
        ),
        Expanded(child: _belowTransport()),
      ],
    ),
  );

  Widget _desktop() => Scaffold(
    appBar: TopNavigation(
      selected: destination,
      onSelect: onSelect,
      status: status,
      recordingLoaded: recordingLoaded,
    ),
    body: _belowTransport(),
  );

  Widget _belowTransport() => transport == null
      ? body
      : Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            transport!,
            Expanded(child: body),
          ],
        );
}
