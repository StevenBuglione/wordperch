import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import 'books.dart';
import 'cover_menu.dart';
import 'jackets.dart';

const pageEdge = 20.0;

void _nothing() {}

Color quiet(BuildContext context) => Tones.of(context).secondary;

Color readingGold(BuildContext context) =>
    Tones.of(context) == Tones.paper ? const Color(0xffb67a1e) : gold;

Color quietOnTint(BuildContext context) =>
    Tones.of(context).ink.withValues(alpha: .7);

class Heading extends StatelessWidget {
  const Heading(
    this.title, {
    this.why,
    this.more = false,
    this.trailing,
    super.key,
  });
  final Widget? trailing;
  final String title;
  final String? why;
  final bool more;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(pageEdge, 0, pageEdge, 14),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          header: true,
          child: Row(
            spacing: 4,
            children: [
              Flexible(
                child: text(
                  title,
                  22,
                  weight: FontWeight.w700,
                  tracking: -.55,
                  height: 1.18,
                ),
              ),
              if (more)
                WpGlyph(Icons.chevron_right, size: 19, color: quiet(context)),
              if (trailing case final control?) ...[const Spacer(), control],
            ],
          ),
        ),
        if (why case final line?) ...[
          gap(2),
          text(line, 15, color: quiet(context), tracking: -.2),
        ],
      ],
    ),
  );
}

class Panel extends StatelessWidget {
  const Panel({
    required this.child,
    this.fill,
    this.padding = const EdgeInsets.all(18),
    this.radius = 24,
    this.name = 'Open',
    super.key,
  });
  final Widget child;
  final Color? fill;
  final EdgeInsets padding;
  final double radius;
  final String name;

  @override
  Widget build(BuildContext context) => Press(
    name,
    _nothing,
    DecoratedBox(
      decoration: BoxDecoration(
        color: fill ?? tabFill(Tones.of(context)),
        borderRadius: BorderRadius.circular(radius),
      ),
      child: Padding(padding: padding, child: child),
    ),
    radius: radius,
    grow: false,
  );
}

class PlaceLine extends StatelessWidget {
  const PlaceLine(this.percent, {this.height = 3, super.key});
  final int percent;
  final double height;

  @override
  Widget build(BuildContext context) => SizedBox(
    height: height,
    child: ClipRRect(
      borderRadius: BorderRadius.circular(height),
      child: LinearProgressIndicator(
        value: percent / 100,
        minHeight: height,
        backgroundColor: Tones.of(context).ink.withValues(alpha: .16),
        color: readingGold(context),
      ),
    ),
  );
}

class ResumeButton extends StatelessWidget {
  const ResumeButton(
    this.label, {
    this.icon = Icons.menu_book,
    this.width,
    this.height = 50,
    this.hold,
    super.key,
  });
  final VoidCallback? hold;
  final String label;
  final IconData? icon;
  final double? width;
  final double height;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final face = tones == Tones.paper ? tones.canvas : Colors.black;
    return Press(
      label,
      _nothing,
      Container(
        width: width,
        constraints: BoxConstraints(minHeight: height),
        padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 7),
        decoration: BoxDecoration(
          color: tones.ink,
          borderRadius: BorderRadius.circular(height),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: 8,
          children: [
            if (icon case final mark? when !giantText(context))
              WpGlyph(mark, size: 20, color: face),
            Flexible(
              child: Text(
                label,
                textAlign: TextAlign.center,
                style: type(
                  height < 44 ? 15 : 17,
                  weight: FontWeight.w600,
                  color: face,
                  tracking: -.3,
                  optical: true,
                ),
              ),
            ),
          ],
        ),
      ),
      grow: false,
      onLongPress: hold,
    );
  }
}

class CoverButton extends StatelessWidget {
  const CoverButton(this.book, this.height, {this.widest, super.key});
  final FrontBook book;
  final double height;
  final double? widest;

  @override
  Widget build(BuildContext context) => Press(
    book.title,
    _nothing,
    SeatedCover(book, height, widest: widest),
    radius: 8,
    onLongPress: () => showCoverMenu(context, book),
  );
}

class BookRowTile extends StatelessWidget {
  const BookRowTile(
    this.book, {
    this.trailing,
    this.note,
    this.last = false,
    this.cover = 66,
    super.key,
  });
  final FrontBook book;
  final String? trailing, note;
  final bool last;
  final double cover;

  @override
  Widget build(BuildContext context) => Press(
    book.title,
    _nothing,
    Padding(
      padding: const EdgeInsets.symmetric(horizontal: pageEdge),
      child: Row(
        children: [
          SizedBox(
            width: cover * .76,
            height: cover + 20,
            child: Align(
              alignment: Alignment.centerLeft,
              child: SeatedCover(book, cover, widest: cover * .72),
            ),
          ),
          gap(12),
          Expanded(
            child: Container(
              constraints: BoxConstraints(minHeight: cover + 20),
              decoration: BoxDecoration(
                border: last
                    ? null
                    : Border(
                        bottom: BorderSide(
                          width: .5,
                          color: Tones.of(context).ink.withValues(alpha: .16),
                        ),
                      ),
              ),
              child: Row(
                spacing: 10,
                children: [
                  Expanded(
                    child: Column(
                      mainAxisAlignment: MainAxisAlignment.center,
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        text(
                          book.title,
                          17,
                          lines: 2,
                          tracking: -.35,
                          height: 1.2,
                        ),
                        gap(2),
                        text(
                          note ?? book.author,
                          15,
                          lines: 1,
                          color: quiet(context),
                          tracking: -.2,
                        ),
                      ],
                    ),
                  ),
                  if (trailing case final words?)
                    text(words, 15, color: quiet(context), tracking: -.2),
                ],
              ),
            ),
          ),
        ],
      ),
    ),
    radius: 12,
    grow: false,
  );
}

bool largeText(BuildContext context) =>
    MediaQuery.textScalerOf(context).scale(10) > 14;

bool giantText(BuildContext context) =>
    MediaQuery.textScalerOf(context).scale(17) > 36;

double pageRoom(BuildContext context, [double less = 0]) =>
    MediaQuery.sizeOf(context).width - pageEdge * 2 - less;

double tileHeight(BuildContext context, double usual) =>
    largeText(context) ? usual * 1.25 : usual;

class TilePairs extends StatelessWidget {
  const TilePairs(this.tiles, {super.key});
  final List<Widget> tiles;

  @override
  Widget build(BuildContext context) {
    final across = largeText(context) ? 1 : 2;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: pageEdge),
      child: Column(
        spacing: 12,
        children: [
          for (var i = 0; i < tiles.length; i += across)
            Row(
              spacing: 12,
              children: [
                for (final tile in tiles.skip(i).take(across))
                  Expanded(child: tile),
              ],
            ),
        ],
      ),
    );
  }
}
