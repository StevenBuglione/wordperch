import 'package:material_ui/material_ui.dart';

import 'symbol_view.dart';
import 'wp_glyph.dart';

class NavigationMark extends StatelessWidget {
  const NavigationMark(this.icon, this.color, this.size, {super.key});
  final IconData icon;
  final Color color;
  final double size;

  static final _filled = <IconData, WpSymbol>{
    Icons.home_outlined: WpSymbol.homeFilled,
    Icons.auto_stories_outlined: WpSymbol.libraryFilled,
    Icons.auto_awesome_motion_outlined: WpSymbol.seriesFilled,
    Icons.history_edu_outlined: WpSymbol.authorFilled,
    Icons.chat_bubble_outline_rounded: WpSymbol.chatsFilled,
    Icons.edit_note_rounded: WpSymbol.notebookFilled,
    Icons.person_outline: WpSymbol.personFilled,
    Icons.grid_view: WpSymbol.gridFilled,
  };

  @override
  Widget build(BuildContext context) {
    final symbol = _filled[icon];
    return symbol == null
        ? WpGlyph(icon, size: size, color: color)
        : SymbolView(symbol, size: size, color: color);
  }
}
