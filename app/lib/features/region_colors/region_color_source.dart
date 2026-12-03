import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../shared_ui/server_reason.dart';
import 'region_palette.dart';

/// Why the colours could not be read or stored, as the interface shows it.
class RegionColorsFailure implements Exception {
  const RegionColorsFailure(this.reason);

  final ServerReason reason;
}

/// Port: the server's terms and colours for regions. Failures are
/// [RegionColorsFailure]s.
abstract interface class RegionColorSource {
  Future<List<RegionColorTerm>> load();

  /// Replaces the whole list; needs the right to manage recordings.
  Future<void> save(List<RegionColorTerm> terms);

  /// Fires when anybody changed the list.
  Stream<void> changes();
}

/// Supplies the [RegionColorSource]; overridden at the application root.
/// Without one, regions keep their plain colour.
final regionColorSourceProvider = Provider<RegionColorSource?>((ref) => null);
