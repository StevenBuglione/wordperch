import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/glass_menu.dart';
import '../ui/reader_sheet.dart';
import '../ui/wp_glyph.dart';

@immutable
class WarmStep {
  const WarmStep(this.name, this.draw, {this.frames = 1, this.prepare});
  final String name;
  final int frames;
  final Future<void> Function()? prepare;
  final Widget Function(BuildContext context, double along) draw;
}

const warmUpSteps = [
  WarmStep('book', _book),
  WarmStep('menu', _menu, frames: 2),
  WarmStep('sheet', _sheet),
  WarmStep('words', _words),
];

const _icons = [
  Icons.chevron_left,
  Icons.chevron_right,
  Icons.close,
  Icons.more_horiz,
  Icons.bookmark_border,
  Icons.headphones_outlined,
  Icons.search,
  Icons.keyboard_arrow_down,
  Icons.keyboard_arrow_up,
  Icons.check,
];

Widget _words(BuildContext context, double along) => ListView(
  physics: const NeverScrollableScrollPhysics(),
  children: [
    Wrap(children: [for (final icon in _icons) WpGlyph(icon, size: 22)]),
    for (final size in const [11.0, 13.0, 15.0, 17.0, 20.0, 34.0])
      text('The quick brown fox jumps over 0123456789', size),
    text('Settings Library Contents', 17, weight: FontWeight.w600),
    text('Settings Library Contents', 28, bold: true),
  ],
);

Widget _menu(BuildContext context, double along) {
  final view = MediaQuery.sizeOf(context);
  return GlassMenuPanel(
    Rect.fromLTWH(view.width - 56, 16, 44, 44),
    AlignmentDirectional.topEnd,
    286,
    AlwaysStoppedAnimation(along),
    (_) => const GlassMenuChoices<int>([
      GlassMenuItem(0, 'Display', Icons.text_fields),
      GlassMenuItem(1, 'Find in book', Icons.search),
      null,
      GlassMenuItem(2, 'About the book', Icons.menu_book_outlined),
    ]),
  );
}

Widget _sheet(BuildContext context, double along) => ColoredBox(
  color: sheetBarrier,
  child: FractionalTranslation(
    translation: Offset(0, .8 - .4 * along),
    child: Material(
      color: Tones.of(context).canvas,
      clipBehavior: Clip.antiAlias,
      shape: const RoundedSuperellipseBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(38)),
      ),
      child: Column(
        children: [
          const SheetGrip(),
          for (var row = 0; row < 6; row++)
            ListTile(
              leading: const WpGlyph(Icons.settings_outlined, size: 22),
              title: text('Chapter $row', 17),
              trailing: const WpGlyph(Icons.chevron_right, size: 16),
            ),
        ],
      ),
    ),
  ),
);

Widget _book(BuildContext context, double along) => ColoredBox(
  color: Tones.of(context).canvas,
  child: Padding(
    padding: const EdgeInsets.all(26),
    child: text(
      'It was a bright cold day, and the lantern by the quay glowed. ' * 8,
      21,
      book: true,
    ),
  ),
);
