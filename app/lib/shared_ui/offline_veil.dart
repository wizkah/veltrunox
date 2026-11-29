import 'package:material_ui/material_ui.dart';

/// Shows its child as it is while [connected]. Otherwise the child is dimmed
/// and cannot be used, and it is built anew, so local entries (a dragged
/// handle, typed text) give way to the shared state.
class OfflineVeil extends StatelessWidget {
  const OfflineVeil({required this.connected, required this.child, super.key});

  final bool connected;
  final Widget child;

  @override
  Widget build(BuildContext context) => KeyedSubtree(
    key: ValueKey(connected),
    child: connected
        ? child
        : ExcludeFocus(
            child: IgnorePointer(child: Opacity(opacity: 0.5, child: child)),
          ),
  );
}
