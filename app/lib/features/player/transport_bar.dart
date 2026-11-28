import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/panel_surface.dart';

/// How the transport bar arranges its parts.
enum TransportBarForm {
  /// Everything in one row, the overview between transport and clock.
  oneRow,

  /// The overview takes a second row.
  twoRows,

  /// Title, play and source in one row, the overview below.
  compact;

  /// From this window width everything stands in one row.
  static const oneRowMin = 1200.0;

  /// Below this width the full transport buttons do not fit beside the title.
  static const twoRowsMin = 900.0;

  static TransportBarForm forWidth(double width) {
    if (width >= oneRowMin) return oneRow;
    if (width >= twoRowsMin) return twoRows;
    return compact;
  }
}

/// The frame of the transport bar: it only places what it is given.
class TransportBar extends StatelessWidget {
  const TransportBar({
    required this.form,
    required this.recording,
    required this.controls,
    required this.overview,
    required this.clock,
    required this.source,
    required this.extra,
    super.key,
  });

  final TransportBarForm form;

  /// The loaded recording, or the way to choose one.
  final Widget recording;

  /// The transport buttons; in the compact form only play.
  final Widget controls;
  final Widget overview;
  final Widget clock;
  final Widget source;

  /// The volume; in the compact form the button for what does not fit.
  final Widget extra;

  static const _titleWidth = 170.0;

  /// From this window width the title gets more room.
  static const _roomyMin = 1360.0;
  static const _roomyTitleWidth = 230.0;
  static const _volumeWidth = 180.0;
  static const _gap = SizedBox(width: AppSpace.s3);
  static const _smallGap = SizedBox(width: AppSpace.s2);

  @override
  Widget build(BuildContext context) => PanelSurface(
    child: switch (form) {
      TransportBarForm.oneRow => Row(
        children: [
          SizedBox(
            width: MediaQuery.sizeOf(context).width >= _roomyMin
                ? _roomyTitleWidth
                : _titleWidth,
            child: recording,
          ),
          _gap,
          controls,
          _gap,
          Expanded(child: overview),
          _gap,
          clock,
          _gap,
          source,
          _gap,
          SizedBox(width: _volumeWidth, child: extra),
        ],
      ),
      TransportBarForm.twoRows => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              Expanded(child: recording),
              _gap,
              controls,
              _gap,
              _shrinking(source),
            ],
          ),
          const SizedBox(height: AppSpace.s2),
          Row(
            children: [
              Expanded(child: overview),
              _gap,
              clock,
              _gap,
              SizedBox(width: _volumeWidth, child: extra),
            ],
          ),
        ],
      ),
      TransportBarForm.compact => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Row(
            children: [
              Expanded(child: recording),
              _smallGap,
              controls,
              _smallGap,
              _shrinking(source),
              extra,
            ],
          ),
          const SizedBox(height: AppSpace.s2),
          Row(
            children: [
              Expanded(child: overview),
              _smallGap,
              clock,
            ],
          ),
        ],
      ),
    },
  );

  static Widget _shrinking(Widget child) => Flexible(
    child: FittedBox(fit: BoxFit.scaleDown, child: child),
  );
}
