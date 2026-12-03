import 'package:material_ui/material_ui.dart';

/// A SHA-256 fingerprint in groups of eight byte pairs per line, so that two
/// people can read it to each other and compare it.
class FingerprintText extends StatelessWidget {
  const FingerprintText(this.fingerprint, {super.key});

  /// Byte pairs in hex, separated by colons.
  final String fingerprint;

  static const _pairsPerLine = 8;

  @override
  Widget build(BuildContext context) {
    final pairs = fingerprint.toUpperCase().split(':');
    final lines = [
      for (var i = 0; i < pairs.length; i += _pairsPerLine)
        pairs
            .sublist(
              i,
              i + _pairsPerLine > pairs.length
                  ? pairs.length
                  : i + _pairsPerLine,
            )
            .join(':'),
    ];
    return SelectableText(
      lines.join('\n'),
      style: const TextStyle(fontFamily: 'monospace', height: 1.4),
    );
  }
}
