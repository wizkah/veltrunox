import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:veltrunox_app/features/region_colors/region_color_source.dart';
import 'package:veltrunox_app/features/region_colors/region_palette.dart';
import 'package:veltrunox_app/shared_ui/server_reason.dart';

/// The server's list of terms and colours, kept in memory.
class FakeRegionColorSource implements RegionColorSource {
  FakeRegionColorSource({List<RegionColorTerm>? terms})
    : terms =
          terms ??
          const [
            RegionColorTerm(term: 'Verse', color: Color(0xFF34D399)),
            RegionColorTerm(term: 'Chorus', color: Color(0xFFF472B6)),
          ];

  List<RegionColorTerm> terms;
  final saved = <List<RegionColorTerm>>[];

  /// Refuses the next save with this code.
  String? refusal;

  final _changes = StreamController<void>.broadcast();

  /// As if somebody else changed the list.
  void changeElsewhere(List<RegionColorTerm> changed) {
    terms = changed;
    _changes.add(null);
  }

  @override
  Future<List<RegionColorTerm>> load() async => List.of(terms);

  @override
  Future<void> save(List<RegionColorTerm> terms) async {
    final refusal = this.refusal;
    if (refusal != null) {
      throw RegionColorsFailure(ServerReason.plain(refusal));
    }
    saved.add(terms);
    this.terms = terms;
  }

  @override
  Stream<void> changes() => _changes.stream;
}
