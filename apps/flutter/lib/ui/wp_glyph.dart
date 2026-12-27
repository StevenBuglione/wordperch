import 'package:material_ui/material_ui.dart';

import 'label_weight.dart';
import 'symbol_names.dart';
import 'tones.dart';
import 'wp_symbol.dart';

class WpGlyph extends Icon {
  const WpGlyph(
    super.icon, {
    super.key,
    super.size,
    super.color,
    super.semanticLabel,
    super.textDirection,
    this.stem,
  });
  final SymbolWeight? stem;

  @override
  Widget build(BuildContext context) {
    final symbol = symbolNames[icon];
    final tint = color == null ? null : Tones.paint(context, color!);
    if (symbol == null) {
      return Icon(
        icon,
        size: size,
        color: tint,
        semanticLabel: semanticLabel,
        textDirection: textDirection,
      );
    }
    final theme = IconTheme.of(context);
    final dimension = size ?? theme.size ?? 24;
    final ink = tint ?? theme.color ?? Colors.black;
    final rtl =
        icon!.matchTextDirection &&
        (textDirection ?? Directionality.of(context)) == TextDirection.rtl;
    return Semantics(
      label: semanticLabel,
      child: Center(
        widthFactor: 1,
        heightFactor: 1,
        child: SizedBox.square(
          dimension: dimension,
          child: SymbolCanvas(
            size: Size.square(dimension),
            painter: _GlyphPainter(
              symbol,
              ink.withValues(alpha: ink.a * (theme.opacity ?? 1)),
              rtl,
              weight: stem,
            ),
          ),
        ),
      ),
    );
  }
}

class _GlyphPainter extends SymbolPaint {
  _GlyphPainter(this.symbol, this.color, this.mirror, {super.weight});
  final WpSymbol symbol;
  final Color color;
  final bool mirror;

  @override
  void paint(Canvas canvas, Size size) {
    if (mirror) {
      canvas.save();
      canvas.translate(size.width, 0);
      canvas.scale(-1, 1);
    }
    symbol.paint(canvas, size, color, weight: drawn);
    if (mirror) canvas.restore();
  }

  @override
  bool shouldRepaint(_GlyphPainter old) =>
      old.symbol != symbol ||
      old.color != color ||
      old.mirror != mirror ||
      old.weight != weight;
}
