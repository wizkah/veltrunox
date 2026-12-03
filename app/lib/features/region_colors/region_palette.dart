import 'package:material_ui/material_ui.dart';

/// One term and the colour of the regions whose name starts with it.
@immutable
class RegionColorTerm {
  const RegionColorTerm({required this.term, required this.color});

  final String term;
  final Color color;

  @override
  bool operator ==(Object other) =>
      other is RegionColorTerm &&
      other.term == term &&
      other.color.toARGB32() == color.toARGB32();

  @override
  int get hashCode => Object.hash(term, color.toARGB32());
}

/// Chooses the colour of a region by the start of its name: "Verse 2" and
/// "verse" are a "Verse", "Versus" is not. The first term that matches wins.
@immutable
class RegionPalette {
  const RegionPalette(this.terms);

  static const empty = RegionPalette([]);

  final List<RegionColorTerm> terms;

  /// `null` where no term matches; the region keeps the plain colour.
  Color? colorOf(String title) {
    final name = title.trim().toLowerCase();
    for (final entry in terms) {
      final term = entry.term.trim().toLowerCase();
      if (term.isEmpty || !name.startsWith(term)) continue;
      if (name.length == term.length || !_isLetter(name[term.length])) {
        return entry.color;
      }
    }
    return null;
  }

  static bool _isLetter(String character) =>
      character.toUpperCase() != character.toLowerCase();
}
