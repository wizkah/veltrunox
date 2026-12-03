import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

/// Keys for the selection while the focus is in the list: Ctrl+A (Cmd+A on a
/// Mac) chooses all listed recordings, Escape chooses none. A click into the
/// list gives it the focus.
class SelectionKeys extends StatefulWidget {
  const SelectionKeys({
    required this.onAll,
    required this.onClear,
    required this.child,
    super.key,
  });

  final VoidCallback onAll;
  final VoidCallback onClear;
  final Widget child;

  @override
  State<SelectionKeys> createState() => _SelectionKeysState();
}

class _SelectionKeysState extends State<SelectionKeys> {
  final _focus = FocusNode(debugLabel: 'recording list');

  @override
  void dispose() {
    _focus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => CallbackShortcuts(
    bindings: {
      const SingleActivator(LogicalKeyboardKey.keyA, control: true):
          widget.onAll,
      const SingleActivator(LogicalKeyboardKey.keyA, meta: true): widget.onAll,
      const SingleActivator(LogicalKeyboardKey.escape): widget.onClear,
    },
    child: Focus(
      focusNode: _focus,
      child: Listener(
        behavior: HitTestBehavior.translucent,
        onPointerDown: (_) {
          if (!_focus.hasFocus) _focus.requestFocus();
        },
        child: widget.child,
      ),
    ),
  );
}
