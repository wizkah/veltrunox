import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import 'address_qr_dialog.dart';
import 'sharing_texts.dart';

/// Where browsers reach the running server. A click on an address shows it
/// as a QR code.
class SharingAddresses extends StatelessWidget {
  const SharingAddresses({required this.addresses, super.key});

  final List<String> addresses;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Text(
        SharingTexts.addresses,
        style: Theme.of(context).textTheme.titleSmall,
      ),
      const SizedBox(height: AppSpace.s1),
      for (final (index, address) in addresses.indexed)
        TextButton.icon(
          icon: const Icon(Icons.qr_code_2),
          label: Text(address),
          onPressed: () =>
              AddressQrDialog.show(context, addresses, initial: index),
        ),
    ],
  );
}
