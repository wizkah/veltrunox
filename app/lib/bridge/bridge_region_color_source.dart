import 'package:material_ui/material_ui.dart';

import '../features/region_colors/region_color_source.dart';
import '../features/region_colors/region_palette.dart';
import '../shared_ui/server_reason.dart';
import 'bridge_session.dart';
import 'generated/api.dart' as rust;
import 'server_reason_of.dart';

/// Adapter: the colours of regions through the Rust client core.
class BridgeRegionColorSource implements RegionColorSource {
  BridgeRegionColorSource({required this.serverUrl, required this.session});

  final String serverUrl;
  final BridgeSession session;

  @override
  Future<List<RegionColorTerm>> load() => _reasoned(() async {
    final items = await rust.regionColors(serverUrl: serverUrl);
    return [
      for (final item in items)
        RegionColorTerm(term: item.term, color: Color(0xFF000000 | item.rgb)),
    ];
  });

  @override
  Future<void> save(List<RegionColorTerm> terms) => _reasoned(
    () => rust.saveRegionColors(
      serverUrl: serverUrl,
      colors: [
        for (final entry in terms)
          rust.RegionColorItem(
            term: entry.term,
            rgb: entry.color.toARGB32() & 0x00FFFFFF,
          ),
      ],
    ),
  );

  @override
  Stream<void> changes() => session.regionColorChanges();

  Future<T> _reasoned<T>(Future<T> Function() call) async {
    try {
      return await call();
    } on rust.RecordingActionError catch (error) {
      throw RegionColorsFailure(switch (error) {
        rust.RecordingActionError_Refused(:final reason) => serverReasonOf(
          reason,
        ),
        rust.RecordingActionError_Failed(:final detail) => ServerReason.plain(
          detail,
        ),
      });
    } on Object catch (error) {
      throw RegionColorsFailure(ServerReason.plain('$error'));
    }
  }
}
