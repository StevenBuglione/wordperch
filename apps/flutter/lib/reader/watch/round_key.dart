import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/symbol_view.dart';
import '../../ui/wp_glyph.dart';

class RoundKey extends StatelessWidget {
  const RoundKey(
    this.name,
    this.icon,
    this.run, {
    this.symbol,
    this.side = 44,
    this.mark = 22,
    super.key,
  });
  final String name;
  final IconData? icon;
  final WpSymbol? symbol;
  final VoidCallback run;
  final double side, mark;

  @override
  Widget build(BuildContext context) => GlassSurface(
    overArtwork: true,
    child: Press(
      name,
      run,
      SizedBox.square(
        dimension: side,
        child: Center(
          child: symbol == null
              ? WpGlyph(icon, size: mark, color: Colors.white)
              : SymbolView(symbol!, size: mark, color: Colors.white),
        ),
      ),
      radius: side / 2,
    ),
  );
}
