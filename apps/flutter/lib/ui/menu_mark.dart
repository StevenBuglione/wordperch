import 'package:material_ui/material_ui.dart';

import 'symbol_names.dart';
import 'symbol_pen.dart';
import 'wp_glyph.dart';
import 'wp_symbol.dart';

class MenuMark extends StatelessWidget {
  const MenuMark(
    this.icon, {
    required this.size,
    required this.color,
    this.symbol,
    this.strong = false,
    super.key,
  });
  final IconData? icon;
  final WpSymbol? symbol;
  final double size;
  final Color color;
  final bool strong;

  static final _middles = <WpSymbol, Offset>{};

  static Offset _middle(WpSymbol symbol) => _middles.putIfAbsent(symbol, () {
    final drawn = symbol.parts
        .where((part) => part.ink != SymbolInk.cut && part.ink != SymbolInk.gap)
        .map((part) => part.path.getBounds())
        .reduce((all, next) => all.expandToInclude(next));
    return const Offset(symbolGrid / 2, symbolGrid / 2) - drawn.center;
  });

  @override
  Widget build(BuildContext context) {
    final symbol = this.symbol ?? symbolNames[icon];
    if (symbol == null) return WpGlyph(icon, size: size, color: color);
    return CustomPaint(
      size: Size.square(size),
      painter: _MarkPainter(
        symbol,
        color,
        strong || MediaQuery.boldTextOf(context)
            ? SymbolWeight.semibold
            : SymbolWeight.regular,
        mirrored:
            (icon?.matchTextDirection ?? false) &&
            Directionality.of(context) == TextDirection.rtl,
      ),
    );
  }
}

class _MarkPainter extends CustomPainter {
  const _MarkPainter(
    this.symbol,
    this.color,
    this.weight, {
    required this.mirrored,
  });
  final WpSymbol symbol;
  final Color color;
  final SymbolWeight weight;
  final bool mirrored;

  @override
  void paint(Canvas canvas, Size size) {
    canvas.save();
    if (mirrored) {
      canvas
        ..translate(size.width, 0)
        ..scale(-1, 1);
    }
    final shift = MenuMark._middle(symbol) * (size.width / symbolGrid);
    canvas.translate(shift.dx, shift.dy);
    symbol.paint(canvas, size, color, weight: weight);
    canvas.restore();
  }

  @override
  bool shouldRepaint(_MarkPainter old) =>
      old.symbol != symbol ||
      old.color != color ||
      old.weight != weight ||
      old.mirrored != mirrored;
}
