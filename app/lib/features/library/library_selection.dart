import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// The recordings chosen in the list for an action on several at once, and the
/// one the last plain or toggling click went to, from which a range extends.
class LibrarySelection {
  const LibrarySelection({this.ids = const {}, this.anchor});

  final Set<int> ids;
  final int? anchor;

  /// Of [listed] (in list order) those that are chosen, so a search that hides
  /// a recording also keeps it out of the action.
  List<int> among(List<int> listed) => [
    for (final id in listed)
      if (ids.contains(id)) id,
  ];
}

/// How a click on a recording changes the selection.
enum SelectionClick {
  /// Only this one.
  only,

  /// Adds or removes this one (Ctrl or Cmd).
  toggle,

  /// From the anchor to this one (Shift).
  range,

  /// Adds the range from the anchor to this one (Ctrl or Cmd with Shift).
  addRange,
}

/// What a click means with the keys held now: Ctrl (Cmd on a Mac) toggles,
/// Shift extends, both add a range.
SelectionClick heldSelectionClick() {
  final keys = HardwareKeyboard.instance;
  final adding = keys.isControlPressed || keys.isMetaPressed;
  if (keys.isShiftPressed) {
    return adding ? SelectionClick.addRange : SelectionClick.range;
  }
  return adding ? SelectionClick.toggle : SelectionClick.only;
}

final librarySelectionProvider =
    NotifierProvider<LibrarySelectionController, LibrarySelection>(
      LibrarySelectionController.new,
    );

/// Changes the selection as clicks, a dragged frame or keys ask.
class LibrarySelectionController extends Notifier<LibrarySelection> {
  /// The selection a dragged frame adds to; `null` while none is dragged.
  Set<int>? _frameBase;

  @override
  LibrarySelection build() => const LibrarySelection();

  /// [listed] is the visible order of the recordings, for ranges.
  void click(int id, SelectionClick click, List<int> listed) {
    final chosen = state.ids;
    final anchor = state.anchor;
    state = switch (click) {
      SelectionClick.only => LibrarySelection(ids: {id}, anchor: id),
      SelectionClick.toggle => LibrarySelection(
        ids: chosen.contains(id) ? ({...chosen}..remove(id)) : {...chosen, id},
        anchor: id,
      ),
      SelectionClick.range => LibrarySelection(
        ids: _range(anchor ?? id, id, listed),
        anchor: anchor ?? id,
      ),
      SelectionClick.addRange => LibrarySelection(
        ids: {...chosen, ..._range(anchor ?? id, id, listed)},
        anchor: anchor ?? id,
      ),
    };
  }

  /// A frame starts to be dragged; with [adding] it keeps what is chosen.
  void startFrame({required bool adding}) {
    _frameBase = adding ? state.ids : const {};
  }

  /// The frame now spans the recordings from [from] to [to] of [listed].
  void frame(int from, int to, List<int> listed) {
    final base = _frameBase;
    if (base == null) return;
    state = LibrarySelection(
      ids: {...base, ..._range(from, to, listed)},
      anchor: from,
    );
  }

  void endFrame() => _frameBase = null;

  void all(List<int> listed) =>
      state = LibrarySelection(ids: listed.toSet(), anchor: state.anchor);

  void clear() => state = const LibrarySelection();

  static Set<int> _range(int from, int to, List<int> listed) {
    final start = listed.indexOf(from);
    final end = listed.indexOf(to);
    if (start < 0 || end < 0) return {to};
    final (low, high) = start <= end ? (start, end) : (end, start);
    return listed.sublist(low, high + 1).toSet();
  }
}
