import 'package:material_ui/material_ui.dart';

import '../../wp_glyph.dart';

class LineGlyph extends StatelessWidget {
  const LineGlyph(
    this.icon, {
    required this.beside,
    required this.size,
    required this.color,
    this.gap = 10,
    super.key,
  });
  final IconData icon;
  final TextStyle beside;
  final double size, gap;
  final Color color;

  @override
  Widget build(BuildContext context) {
    final scaler = MediaQuery.textScalerOf(context);
    final tall = scaler.scale(beside.fontSize!) * (beside.height ?? 1.3);
    final grown = scaler.scale(size).clamp(size, size * 1.7);
    return Padding(
      padding: EdgeInsetsDirectional.only(end: gap),
      child: SizedBox(
        height: tall,
        child: Center(
          child: WpGlyph(icon, size: grown, color: color),
        ),
      ),
    );
  }
}
