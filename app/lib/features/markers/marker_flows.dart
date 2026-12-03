import 'package:material_ui/material_ui.dart';

import '../../shared_ui/confirm_dialog.dart';
import '../../shared_ui/toast_notice.dart';
import 'marker.dart';
import 'marker_controller.dart';
import 'marker_texts.dart';
import 'marker_form_dialog.dart';

/// The user flows around markers: ask in a form or dialog, write, and tell the
/// user when the server did not take the change.
class MarkerFlows {
  MarkerFlows({
    required this.context,
    required this.controller,
    required this.lengthMs,
  });

  final BuildContext context;
  final MarkerController controller;

  /// The recording's length, if known.
  final int? lengthMs;

  /// Opens the form, with the start at `playheadMs` and the end at the end of
  /// the recording, and adds what it describes (a label if the end is left empty).
  Future<void> addRegion({required int playheadMs}) async {
    final draft = await MarkerFormDialog.show(
      context,
      heading: MarkerTexts.addRegion,
      startMs: playheadMs,
      endMs: lengthMs ?? playheadMs,
      lengthMs: lengthMs,
    );
    if (draft == null) return;
    _report(
      await controller.add(
        title: draft.title,
        startMs: draft.startMs,
        endMs: draft.endMs,
      ),
    );
  }

  /// Opens the form with the marker's values; the changed marker may turn from
  /// a label into a region or back.
  Future<void> edit(Marker marker) async {
    final draft = await MarkerFormDialog.show(
      context,
      heading: MarkerTexts.editMarker,
      title: marker.title,
      startMs: marker.startMs,
      endMs: switch (marker) {
        LabelMarker() => null,
        RegionMarker(:final endMs) => endMs,
      },
      lengthMs: lengthMs,
    );
    if (draft == null) return;
    _report(
      await controller.change(
        marker,
        title: draft.title,
        startMs: draft.startMs,
        endMs: draft.endMs,
      ),
    );
  }

  /// Asks for the name and times of a new region over the whole span of
  /// [markers] and adds it; the markers stay. Returns whether it was written.
  Future<bool> addCovering(List<Marker> markers) async {
    final span = spanOfMarkers(markers);
    final draft = await MarkerFormDialog.show(
      context,
      heading: MarkerTexts.regionFromSelection,
      title: markers.map((marker) => marker.title).join(' + '),
      startMs: span.startMs,
      endMs: span.endMs,
      lengthMs: lengthMs,
    );
    if (draft == null) return false;
    final accepted = await controller.add(
      title: draft.title,
      startMs: draft.startMs,
      endMs: draft.endMs,
    );
    _report(accepted);
    return accepted;
  }

  /// Adds a second region with the same times.
  Future<void> duplicate(RegionMarker region) async => _report(
    await controller.addRegion(
      title: MarkerTexts.copyName(region.title),
      startMs: region.startMs,
      endMs: region.endMs,
    ),
  );

  /// Replaces [region] by the parts before and after [positionMs].
  Future<void> split(RegionMarker region, int positionMs) async {
    if (positionMs <= region.startMs || positionMs >= region.endMs) {
      ToastNotice.show(
        context,
        kind: ToastKind.error,
        message: MarkerTexts.playheadOutsideRegion,
      );
      return;
    }
    _report(await controller.splitRegion(region, positionMs: positionMs));
  }

  Future<void> delete(Marker marker) async {
    final confirmed = await ConfirmDialog.ask(
      context,
      title: MarkerTexts.deleteTitle,
      message: MarkerTexts.deleteMessage(marker.title),
      confirmLabel: MarkerTexts.delete,
      cancelLabel: MarkerTexts.cancel,
    );
    if (confirmed) _report(await controller.delete(marker));
  }

  /// Deletes [markers] after one confirmation that counts them. Returns
  /// whether all of them were deleted.
  Future<bool> deleteAll(List<Marker> markers) async {
    final confirmed = await ConfirmDialog.ask(
      context,
      title: MarkerTexts.deleteSeveralTitle(markers.length),
      message: MarkerTexts.deleteSeveralMessage(markers.length),
      confirmLabel: MarkerTexts.delete,
      cancelLabel: MarkerTexts.cancel,
    );
    if (!confirmed) return false;
    var all = true;
    for (final marker in markers) {
      all = await controller.delete(marker) && all;
    }
    _report(all);
    return all;
  }

  void _report(bool accepted) {
    if (accepted || !context.mounted) return;
    ToastNotice.show(
      context,
      kind: ToastKind.error,
      message: controller.failureMessage,
    );
  }
}
