import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'marker.dart';

enum MarkerKind { label, region }

/// Names one marker in the selection; labels and regions have ids of their own.
typedef MarkerKey = ({MarkerKind kind, int id});

MarkerKey markerKeyOf(Marker marker) => (
  kind: marker is RegionMarker ? MarkerKind.region : MarkerKind.label,
  id: marker.id,
);

/// The markers ticked in the list; local to this client. Keys of markers that
/// no longer exist are ignored by the readers, not removed here.
class MarkerSelection extends Notifier<Set<MarkerKey>> {
  @override
  Set<MarkerKey> build() => const {};

  void toggle(MarkerKey key) =>
      state = state.contains(key) ? ({...state}..remove(key)) : {...state, key};

  void clear() => state = const {};
}

final markerSelectionProvider =
    NotifierProvider.family<MarkerSelection, Set<MarkerKey>, int>(
      (recordingId) => MarkerSelection(),
    );

/// Whether the list offers to tick markers; local to this client.
class MarkerSelecting extends Notifier<bool> {
  MarkerSelecting(this.recordingId);

  final int recordingId;

  @override
  bool build() => false;

  /// Switches ticking on or off; switching it off drops what was ticked.
  void toggle() {
    state = !state;
    if (!state) ref.read(markerSelectionProvider(recordingId).notifier).clear();
  }
}

final markerSelectingProvider =
    NotifierProvider.family<MarkerSelecting, bool, int>(MarkerSelecting.new);

/// The ticked markers that still exist, in time order.
List<Marker> selectedMarkers(List<Marker> all, Set<MarkerKey> keys) =>
    (all.where((marker) => keys.contains(markerKeyOf(marker))).toList()..sort(
      (a, b) => a.startMs != b.startMs
          ? a.startMs.compareTo(b.startMs)
          : a.id.compareTo(b.id),
    ));

/// The ids of the ticked regions, for the lanes of the waveform.
Set<int> selectedRegionIds(Set<MarkerKey> keys) => {
  for (final key in keys)
    if (key.kind == MarkerKind.region) key.id,
};
