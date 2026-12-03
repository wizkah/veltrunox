import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/app_icon_button.dart';
import 'marker_texts.dart';

/// Below the marker list, always shown: on the left what adds a region, on the
/// right what deletes the ticked markers. With two or more ticked, adding
/// makes one region over all of them.
class MarkerListFooter extends StatelessWidget {
  const MarkerListFooter({
    required this.selectedCount,
    required this.onAdd,
    required this.onAddFromSelection,
    required this.onDeleteSelection,
    super.key,
  });

  final int selectedCount;
  final VoidCallback onAdd;
  final VoidCallback onAddFromSelection;
  final VoidCallback onDeleteSelection;

  @override
  Widget build(BuildContext context) {
    final several = selectedCount >= 2;
    return Row(
      children: [
        AppIconButton(
          tooltip: several
              ? MarkerTexts.regionFromSelection
              : MarkerTexts.addRegion,
          icon: several ? Icons.merge_type : Icons.add,
          framed: true,
          onPressed: several ? onAddFromSelection : onAdd,
        ),
        const SizedBox(width: AppSpace.s2),
        AppIconButton(
          tooltip: MarkerTexts.deleteSelection,
          icon: Icons.remove,
          framed: true,
          onPressed: selectedCount > 0 ? onDeleteSelection : null,
        ),
        if (selectedCount > 0) ...[
          const SizedBox(width: AppSpace.s3),
          Text(MarkerTexts.selectedCount(selectedCount)),
        ],
      ],
    );
  }
}
