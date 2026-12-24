import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/menu_look.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'held_book.dart';
import 'held_card.dart';
import 'i18n/language.dart';

class HeldTitle extends StatelessWidget {
  const HeldTitle(this.facts, this.open, {super.key});
  final HeldBook facts;
  final VoidCallback open;

  static const _tracking = -.08;

  @override
  Widget build(BuildContext context) {
    final w = context.words, book = facts.book;
    return ListenableBuilder(
      listenable: facts.changes ?? kAlwaysDismissedAnimation,
      builder: (context, _) {
        final lines = facts.lines?.call(w) ?? const [];
        return Press(
          [
            w.readerAboutBook,
            book.title,
            ?book.author,
            ...facts.told(w),
          ].join(', '),
          open,
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(16, 16, 14, 16),
            child: Row(
              crossAxisAlignment: MenuLook.of(context).large
                  ? CrossAxisAlignment.start
                  : CrossAxisAlignment.center,
              spacing: 14,
              children: [
                BookCover(
                  facts.session,
                  book,
                  HeldCardSize.cover,
                  cut: CoverCut.whole,
                ),
                Expanded(child: _words(context, lines)),
                WpGlyph(
                  Icons.chevron_right,
                  size: 20 * MenuLook.of(context).marks,
                  color: _quiet(context),
                ),
              ],
            ),
          ),
          grow: false,
          radius: HeldCardSize.corner,
        );
      },
    );
  }

  Color _quiet(BuildContext context) =>
      GlassSurface.quiet(context, Tones.of(context).coverCaption);

  Widget _words(BuildContext context, List<List<String>> lines) {
    final large = MenuLook.of(context).large;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 2,
      children: [
        text(
          facts.book.title,
          17,
          weight: FontWeight.w600,
          height: 1.2,
          tracking: -.32,
          lines: large ? 4 : 2,
        ),
        if (facts.book.author case final author?)
          text(
            author,
            15,
            height: 1.25,
            tracking: -.2,
            lines: large ? 3 : 1,
            color: _quiet(context),
          ),
        const SizedBox(height: 2),
        for (final parts in lines)
          LayoutBuilder(
            builder: (context, room) => _facts(context, parts, room.maxWidth),
          ),
      ],
    );
  }

  Widget _facts(BuildContext context, List<String> parts, double width) {
    final whole = HeldBook.joined(parts);
    final apart = parts.length > 1 && _wide(context, whole) > width;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 2,
      children: [
        for (final line in apart ? parts : [whole])
          text(
            line,
            13,
            height: 1.3,
            tracking: _tracking,
            lines: MenuLook.of(context).large ? 4 : 2,
            color: _quiet(context),
          ),
      ],
    );
  }

  double _wide(BuildContext context, String line) {
    final painter = TextPainter(
      text: TextSpan(
        text: line,
        style: type(
          13,
          optical: true,
          tracking: _tracking,
          weight: MediaQuery.boldTextOf(context) ? FontWeight.w600 : null,
        ),
      ),
      textDirection: Directionality.of(context),
      textScaler: MediaQuery.textScalerOf(context),
    )..layout();
    final width = painter.width;
    painter.dispose();
    return width;
  }
}
