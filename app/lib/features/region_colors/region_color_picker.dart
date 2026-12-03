import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../design/tokens/app_colors.dart';
import '../../design/tokens/app_geometry.dart';
import '../../shared_ui/action_button.dart';
import 'region_colors_texts.dart';

/// The colour as `#RRGGBB`.
String hexOf(Color color) =>
    '#${(color.toARGB32() & 0xFFFFFF).toRadixString(16).padLeft(6, '0').toUpperCase()}';

/// The colour of `#RRGGBB` or `RRGGBB`; `null` for anything else.
Color? colorOfHex(String text) {
  final digits = text.trim().replaceFirst('#', '');
  if (!RegExp(r'^[0-9a-fA-F]{6}$').hasMatch(digits)) return null;
  return Color(0xFF000000 | int.parse(digits, radix: 16));
}

/// Chooses a colour from a few that read well on the dark surface, or by its
/// hex value. Resolves to the colour, or `null` if cancelled.
class RegionColorPicker extends StatefulWidget {
  const RegionColorPicker({required this.initial, super.key});

  final Color initial;

  static Future<Color?> show(BuildContext context, Color initial) =>
      showDialog<Color>(
        context: context,
        builder: (_) => RegionColorPicker(initial: initial),
      );

  /// Bright enough for the lanes and the list on the dark surface.
  static const swatches = [
    Color(0xFF60A5FA),
    Color(0xFF34D399),
    Color(0xFFF472B6),
    Color(0xFFA78BFA),
    Color(0xFF94A3B8),
    Color(0xFF2DD4BF),
    Color(0xFFFACC15),
    Color(0xFF818CF8),
    Color(0xFFFB923C),
    Color(0xFFF87171),
    Color(0xFFA3E635),
    Color(0xFF22D3EE),
  ];

  @override
  State<RegionColorPicker> createState() => _RegionColorPickerState();
}

class _RegionColorPickerState extends State<RegionColorPicker> {
  late Color _color = widget.initial;
  late final _hex = TextEditingController(text: hexOf(widget.initial));
  bool _hexInvalid = false;

  @override
  void dispose() {
    _hex.dispose();
    super.dispose();
  }

  void _choose(Color color) => setState(() {
    _color = color;
    _hex.text = hexOf(color);
    _hexInvalid = false;
  });

  @override
  Widget build(BuildContext context) => AlertDialog(
    title: Text(RegionColorsTexts.chooseColor),
    content: SizedBox(
      width: 300,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Wrap(
            spacing: AppSpace.s2,
            runSpacing: AppSpace.s2,
            children: [
              for (final swatch in RegionColorPicker.swatches)
                _Swatch(
                  color: swatch,
                  chosen: swatch.toARGB32() == _color.toARGB32(),
                  onTap: () => _choose(swatch),
                ),
            ],
          ),
          const SizedBox(height: AppSpace.s4),
          TextField(
            controller: _hex,
            maxLength: 7,
            inputFormatters: [
              FilteringTextInputFormatter.allow(RegExp('[#0-9a-fA-F]')),
            ],
            decoration: InputDecoration(
              labelText: RegionColorsTexts.hex,
              errorText: _hexInvalid ? RegionColorsTexts.hexInvalid : null,
              prefixIcon: Icon(Icons.circle, color: _color),
              counterText: '',
            ),
            onChanged: (text) {
              final color = colorOfHex(text);
              setState(() {
                _hexInvalid = color == null;
                if (color != null) _color = color;
              });
            },
          ),
        ],
      ),
    ),
    actions: [
      ActionButton(
        label: RegionColorsTexts.cancel,
        kind: ActionKind.secondary,
        onPressed: () => Navigator.of(context).pop(),
      ),
      ActionButton(
        label: RegionColorsTexts.apply,
        onPressed: _hexInvalid ? null : () => Navigator.of(context).pop(_color),
      ),
    ],
  );
}

class _Swatch extends StatelessWidget {
  const _Swatch({
    required this.color,
    required this.chosen,
    required this.onTap,
  });

  final Color color;
  final bool chosen;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    selected: chosen,
    label: hexOf(color),
    child: InkWell(
      onTap: onTap,
      customBorder: const CircleBorder(),
      child: Container(
        width: AppSpace.s8,
        height: AppSpace.s8,
        decoration: BoxDecoration(
          color: color,
          shape: BoxShape.circle,
          border: Border.all(
            color: chosen ? AppColors.textPrimary : Colors.transparent,
            width: AppSize.focusRingWidth,
          ),
        ),
      ),
    ),
  );
}
