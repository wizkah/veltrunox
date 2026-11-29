import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'mix_strip.dart';

/// Strips side by side, sharing the width; more than fit scroll sideways.
class MixStripRow extends StatelessWidget {
  const MixStripRow({required this.strips, super.key});

  final List<Widget> strips;

  static const _maxWidth = 140.0;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, constraints) {
      final width = (constraints.maxWidth / math.max(1, strips.length)).clamp(
        MixStrip.minWidth,
        _maxWidth,
      );
      return SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            for (final strip in strips) SizedBox(width: width, child: strip),
          ],
        ),
      );
    },
  );
}
