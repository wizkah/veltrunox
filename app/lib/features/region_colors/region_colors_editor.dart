import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import 'region_color_picker.dart';
import 'region_colors_texts.dart';
import 'region_palette.dart';

/// The most terms and the longest term the server takes.
const maxRegionColors = 64;
const maxRegionTermChars = 40;

/// Edits the list of terms and colours: change a term or its colour, move it
/// up or down (the first match wins), remove it, add one. Nothing is stored
/// until "Save"; "Discard" goes back to [initial].
class RegionColorsEditor extends StatefulWidget {
  const RegionColorsEditor({
    required this.initial,
    required this.onSave,
    super.key,
  });

  final List<RegionColorTerm> initial;

  /// Stores the list; resolves to a message on failure, `null` on success.
  final Future<String?> Function(List<RegionColorTerm> terms) onSave;

  @override
  State<RegionColorsEditor> createState() => _RegionColorsEditorState();
}

class _Draft {
  _Draft(String term, this.color) : term = TextEditingController(text: term);

  final TextEditingController term;
  Color color;
}

class _RegionColorsEditorState extends State<RegionColorsEditor> {
  late List<_Draft> _drafts = _draftsOf(widget.initial);
  bool _busy = false;
  bool _submitted = false;

  static List<_Draft> _draftsOf(List<RegionColorTerm> terms) => [
    for (final entry in terms) _Draft(entry.term, entry.color),
  ];

  @override
  void didUpdateWidget(RegionColorsEditor oldWidget) {
    super.didUpdateWidget(oldWidget);
    // Somebody else changed the list; an untouched editor follows.
    if (!_listEquals(oldWidget.initial, widget.initial) &&
        !_changed(oldWidget.initial)) {
      _replace(widget.initial);
    }
  }

  @override
  void dispose() {
    for (final draft in _drafts) {
      draft.term.dispose();
    }
    super.dispose();
  }

  List<RegionColorTerm> get _terms => [
    for (final draft in _drafts)
      RegionColorTerm(term: draft.term.text.trim(), color: draft.color),
  ];

  bool _changed(List<RegionColorTerm> against) => !_listEquals(_terms, against);

  static bool _listEquals(List<RegionColorTerm> a, List<RegionColorTerm> b) {
    if (a.length != b.length) return false;
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }

  void _replace(List<RegionColorTerm> terms) {
    for (final draft in _drafts) {
      draft.term.dispose();
    }
    _drafts = _draftsOf(terms);
    _submitted = false;
  }

  String? _errorOf(int index) {
    if (!_submitted) return null;
    final term = _drafts[index].term.text.trim();
    if (term.isEmpty) return RegionColorsTexts.emptyTerm;
    if (term.characters.length > maxRegionTermChars) {
      return RegionColorsTexts.tooLong(maxRegionTermChars);
    }
    final lower = term.toLowerCase();
    for (var i = 0; i < index; i++) {
      if (_drafts[i].term.text.trim().toLowerCase() == lower) {
        return RegionColorsTexts.duplicateTerm;
      }
    }
    return null;
  }

  bool get _valid {
    for (var i = 0; i < _drafts.length; i++) {
      if (_errorOf(i) != null) return false;
    }
    return true;
  }

  Future<void> _save() async {
    setState(() => _submitted = true);
    if (!_valid) return;
    setState(() => _busy = true);
    final failure = await widget.onSave(_terms);
    if (!mounted) return;
    setState(() {
      _busy = false;
      if (failure == null) _submitted = false;
    });
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(
        SnackBar(
          content: Text(
            failure == null
                ? RegionColorsTexts.saved
                : RegionColorsTexts.failed(failure),
          ),
        ),
      );
  }

  void _move(int index, int by) => setState(() {
    final draft = _drafts.removeAt(index);
    _drafts.insert(index + by, draft);
  });

  void _remove(int index) =>
      setState(() => _drafts.removeAt(index).term.dispose());

  void _add() => setState(
    () => _drafts.add(
      _Draft(
        '',
        RegionColorPicker.swatches[_drafts.length %
            RegionColorPicker.swatches.length],
      ),
    ),
  );

  Future<void> _pick(int index) async {
    final color = await RegionColorPicker.show(context, _drafts[index].color);
    if (color != null && mounted) setState(() => _drafts[index].color = color);
  }

  @override
  Widget build(BuildContext context) {
    final changed = _changed(widget.initial);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          RegionColorsTexts.intro,
          style: Theme.of(context).textTheme.bodySmall,
        ),
        const SizedBox(height: AppSpace.s3),
        for (var i = 0; i < _drafts.length; i++)
          Padding(
            key: ObjectKey(_drafts[i]),
            padding: const EdgeInsets.only(bottom: AppSpace.s2),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                IconButton(
                  tooltip:
                      '${RegionColorsTexts.chooseColor}: ${hexOf(_drafts[i].color)}',
                  icon: Icon(Icons.circle, color: _drafts[i].color),
                  onPressed: () => _pick(i),
                ),
                const SizedBox(width: AppSpace.s2),
                Expanded(
                  child: TextField(
                    controller: _drafts[i].term,
                    maxLength: maxRegionTermChars,
                    style: Theme.of(context).textTheme.bodyMedium,
                    decoration: InputDecoration(
                      labelText: RegionColorsTexts.term,
                      errorText: _errorOf(i),
                      counterText: '',
                      isDense: true,
                    ),
                    onChanged: (_) => setState(() {}),
                  ),
                ),
                IconButton(
                  tooltip: RegionColorsTexts.moveUp,
                  icon: const Icon(Icons.arrow_upward),
                  onPressed: i == 0 ? null : () => _move(i, -1),
                ),
                IconButton(
                  tooltip: RegionColorsTexts.moveDown,
                  icon: const Icon(Icons.arrow_downward),
                  onPressed: i == _drafts.length - 1 ? null : () => _move(i, 1),
                ),
                IconButton(
                  tooltip: RegionColorsTexts.remove,
                  icon: const Icon(Icons.remove_circle_outline),
                  onPressed: () => _remove(i),
                ),
              ],
            ),
          ),
        const SizedBox(height: AppSpace.s2),
        Wrap(
          spacing: AppSpace.s2,
          runSpacing: AppSpace.s2,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            ActionButton(
              label: RegionColorsTexts.add,
              icon: Icons.add,
              kind: ActionKind.secondary,
              onPressed: _drafts.length >= maxRegionColors ? null : _add,
            ),
            ActionButton(
              label: RegionColorsTexts.discard,
              kind: ActionKind.secondary,
              onPressed: changed && !_busy
                  ? () => setState(() => _replace(widget.initial))
                  : null,
            ),
            ActionButton(
              label: RegionColorsTexts.save,
              icon: Icons.save_outlined,
              loading: _busy,
              onPressed: changed ? _save : null,
            ),
          ],
        ),
      ],
    );
  }
}
