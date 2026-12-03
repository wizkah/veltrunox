import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'region_color_source.dart';
import 'region_palette.dart';

/// The terms and colours of the server, kept up to date with the changes of
/// others.
final regionColorsProvider =
    AsyncNotifierProvider<RegionColorsController, List<RegionColorTerm>>(
      RegionColorsController.new,
    );

class RegionColorsController extends AsyncNotifier<List<RegionColorTerm>> {
  @override
  Future<List<RegionColorTerm>> build() {
    final source = ref.watch(regionColorSourceProvider);
    if (source == null) return Future.value(const []);
    final changes = source.changes().listen((_) => _reload(source));
    ref.onDispose(changes.cancel);
    return source.load();
  }

  Future<void> _reload(RegionColorSource source) async {
    final reloaded = await AsyncValue.guard(source.load);
    // A failed reload keeps the colours shown; the next change tries again.
    if (ref.mounted && !reloaded.hasError) state = reloaded;
  }

  /// Stores [terms] for everybody; throws [RegionColorsFailure] if refused.
  Future<void> save(List<RegionColorTerm> terms) async {
    final source = ref.read(regionColorSourceProvider);
    if (source == null) return;
    await source.save(terms);
    if (ref.mounted) state = AsyncData(terms);
  }
}

/// What regions are drawn in; plain while the list is not loaded.
final regionPaletteProvider = Provider<RegionPalette>(
  (ref) => RegionPalette(ref.watch(regionColorsProvider).value ?? const []),
);
