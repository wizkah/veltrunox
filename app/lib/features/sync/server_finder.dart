import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import 'discovered_server_list.dart';
import 'sync_models.dart';
import 'sync_texts.dart';

/// The first step of the pairing: a search of the local network, or an
/// address typed by hand for another network or where nothing is found.
class ServerFinder extends StatefulWidget {
  const ServerFinder({
    required this.found,
    required this.searching,
    required this.onSearch,
    required this.onCheck,
    super.key,
  });

  /// `null` before the first search.
  final List<FoundServer>? found;
  final bool searching;
  final VoidCallback onSearch;

  /// Checks the server at the address.
  final void Function(String url) onCheck;

  @override
  State<ServerFinder> createState() => _ServerFinderState();
}

class _ServerFinderState extends State<ServerFinder> {
  final _address = TextEditingController();
  bool _submitted = false;

  @override
  void dispose() {
    _address.dispose();
    super.dispose();
  }

  void _check() {
    setState(() => _submitted = true);
    final address = _address.text.trim();
    if (address.isNotEmpty) widget.onCheck(address);
  }

  @override
  Widget build(BuildContext context) {
    final found = widget.found;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(SyncTexts.searchHint),
        const SizedBox(height: AppSpace.s2),
        Align(
          alignment: Alignment.centerLeft,
          child: ActionButton(
            label: found == null ? SyncTexts.search : SyncTexts.searchAgain,
            icon: Icons.search,
            loading: widget.searching,
            onPressed: widget.onSearch,
          ),
        ),
        if (widget.searching) ...[
          const SizedBox(height: AppSpace.s2),
          Text(SyncTexts.searching),
        ] else if (found != null) ...[
          const SizedBox(height: AppSpace.s2),
          DiscoveredServerList(
            found: found,
            onChoose: (server) => widget.onCheck(server.url),
          ),
        ],
        const SizedBox(height: AppSpace.s4),
        Text(SyncTexts.byHand),
        const SizedBox(height: AppSpace.s2),
        TextField(
          controller: _address,
          onSubmitted: (_) => _check(),
          decoration: InputDecoration(
            labelText: SyncTexts.address,
            hintText: SyncTexts.addressHint,
            errorText: _submitted && _address.text.trim().isEmpty
                ? SyncTexts.required
                : null,
          ),
        ),
        const SizedBox(height: AppSpace.s3),
        Align(
          alignment: Alignment.centerLeft,
          child: ActionButton(
            label: SyncTexts.check,
            kind: ActionKind.secondary,
            onPressed: _check,
          ),
        ),
      ],
    );
  }
}
