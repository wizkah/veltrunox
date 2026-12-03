import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import 'address_qr.dart';
import 'sharing_texts.dart';

/// The addresses of the running server, each as a QR code to scan with a
/// phone, starting with [initial]. Several addresses are paged through.
class AddressQrDialog extends StatefulWidget {
  const AddressQrDialog({required this.addresses, this.initial = 0, super.key});

  final List<String> addresses;
  final int initial;

  static Future<void> show(
    BuildContext context,
    List<String> addresses, {
    int initial = 0,
  }) => showDialog<void>(
    context: context,
    builder: (_) => AddressQrDialog(addresses: addresses, initial: initial),
  );

  @override
  State<AddressQrDialog> createState() => _AddressQrDialogState();
}

class _AddressQrDialogState extends State<AddressQrDialog> {
  late int _index = widget.initial.clamp(0, widget.addresses.length - 1);

  String get _address => widget.addresses[_index];

  @override
  Widget build(BuildContext context) {
    final several = widget.addresses.length > 1;
    return AlertDialog(
      title: Text(SharingTexts.scanTitle),
      content: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            SharingTexts.scanHint,
            style: Theme.of(context).textTheme.bodySmall,
            textAlign: TextAlign.center,
          ),
          const SizedBox(height: AppSpace.s4),
          AddressQr(key: ValueKey(_address), data: _address),
          const SizedBox(height: AppSpace.s3),
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (several)
                IconButton(
                  tooltip: SharingTexts.previousAddress,
                  icon: const Icon(Icons.chevron_left),
                  onPressed: _index == 0
                      ? null
                      : () => setState(() => _index--),
                ),
              Flexible(child: SelectableText(_address)),
              if (several)
                IconButton(
                  tooltip: SharingTexts.nextAddress,
                  icon: const Icon(Icons.chevron_right),
                  onPressed: _index == widget.addresses.length - 1
                      ? null
                      : () => setState(() => _index++),
                ),
            ],
          ),
        ],
      ),
      actions: [
        ActionButton(
          label: SharingTexts.copyAddress,
          icon: Icons.copy,
          kind: ActionKind.secondary,
          onPressed: () => Clipboard.setData(ClipboardData(text: _address)),
        ),
        ActionButton(
          label: SharingTexts.close,
          onPressed: () => Navigator.of(context).pop(),
        ),
      ],
    );
  }
}
