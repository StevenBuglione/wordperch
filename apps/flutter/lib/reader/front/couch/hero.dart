import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/film_window.dart';
import '../../../ui/text_ruler.dart';
import '../../../ui/wp_glyph.dart';
import '../../library_session.dart';
import '../seated_cover.dart';
import 'linked_cover.dart';
import 'look.dart';
import 'tales.dart';

typedef HeroFacts = List<String> Function(BuildContext context, BookTale tale);

class CouchHeroPage extends StatelessWidget {
  const CouchHeroPage(
    this.session,
    this.book, {
    required this.ways,
    required this.badge,
    required this.first,
    required this.second,
    this.height = 900,
    this.floor = 775,
    this.coverTop = 118,
    this.cover = 640,
    this.most = 4,
    this.tale,
    this.mark,
    this.asks,
    this.opened = false,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final IconData? mark;
  final String? asks;
  final Widget ways;
  final HeroFacts badge, first, second;
  final double height, floor, coverTop, cover;
  final int most;
  final BookTale? tale;
  final bool opened;

  static const _gap = 24.0, _beside = 1140.0, _asks = 26.0;

  @override
  Widget build(BuildContext context) {
    final buttons = CouchButton.heightIn(context);
    final asked = asks == null ? 0.0 : CouchSize.lines(context, _asks, 1) + 14;
    return SizedBox(
      height: height,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          PositionedDirectional(
            end: 190,
            top: coverTop,
            width: 480,
            height: cover,
            child: GivesWayToFilm(
              child: _turning(
                context,
                Align(
                  key: ValueKey(book.id),
                  alignment: AlignmentDirectional.centerEnd,
                  child: _Standing(
                    session,
                    CoverRef.of(book),
                    cover,
                    opened: opened,
                  ),
                ),
                AlignmentDirectional.centerEnd,
              ),
            ),
          ),
          PositionedDirectional(
            start: CouchSize.edge,
            top: 128,
            width: 1080,
            height: floor - buttons - asked - _gap - 128,
            child: _turning(
              context,
              _Told(
                session,
                book,
                badge: badge,
                first: first,
                second: second,
                most: most,
                tale: tale,
                mark: mark,
                key: ValueKey(book.id),
              ),
              AlignmentDirectional.bottomStart,
            ),
          ),
          if (asks case final line?)
            PositionedDirectional(
              start: CouchSize.edge,
              top: floor - buttons - asked,
              width: _beside,
              child: Semantics(
                liveRegion: true,
                child: text(
                  line,
                  _asks,
                  color: Tones.of(context).ink.withValues(alpha: .7),
                  lines: 1,
                ),
              ),
            ),
          PositionedDirectional(
            start: CouchSize.edge,
            top: floor - buttons,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: _beside),
              child: FittedBox(
                fit: BoxFit.scaleDown,
                alignment: AlignmentDirectional.centerStart,
                child: ways,
              ),
            ),
          ),
        ],
      ),
    );
  }

  static Widget _turning(
    BuildContext context,
    Widget child,
    AlignmentGeometry at,
  ) => AnimatedSwitcher(
    duration: motion(context, 300),
    switchInCurve: Curves.easeOut,
    switchOutCurve: Curves.easeIn,
    layoutBuilder: (now, before) =>
        Stack(alignment: at, fit: StackFit.expand, children: [...before, ?now]),
    child: child,
  );
}

class _Standing extends StatelessWidget {
  const _Standing(this.session, this.book, this.height, {required this.opened});
  final bool opened;
  final LibrarySession session;
  final CoverRef book;
  final double height;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      borderRadius: BorderRadius.circular(14),
      boxShadow: const [
        BoxShadow(
          color: Color(0x8c000000),
          blurRadius: 110,
          offset: Offset(0, 50),
        ),
      ],
    ),
    child: opened
        ? LinkedCover.opened(session, book, corner: _corner, child: _cover)
        : _cover,
  );

  static const _corner = 14.0;

  Widget get _cover => ClipRRect(
    borderRadius: BorderRadius.circular(_corner),
    child: SeatedCover(session, book, height, widest: 480, marked: false),
  );
}

class _Told extends StatefulWidget {
  const _Told(
    this.session,
    this.book, {
    required this.badge,
    required this.first,
    required this.second,
    required this.most,
    this.tale,
    this.mark,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final HeroFacts badge, first, second;
  final int most;
  final BookTale? tale;
  final IconData? mark;

  @override
  State<_Told> createState() => _ToldState();
}

class _ToldState extends State<_Told> {
  late BookTale _found = BookTales.of(widget.session).now(widget.book);

  BookTale get _tale => widget.tale ?? _found;

  @override
  void initState() {
    super.initState();
    if (widget.tale == null) unawaited(_ask());
  }

  Future<void> _ask() async {
    final tale = await BookTales.of(widget.session).read(widget.book);
    if (mounted && tale != _found) setState(() => _found = tale);
  }

  static const _wide = 860.0, _aboutWide = 780.0;
  static const _badge = 23.0, _facts = 27.0, _about = 25.0, _open = 1.36;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, room) {
      final ink = Tones.of(context).ink;
      final scale = MediaQuery.textScalerOf(context);
      final ruler = TextRuler(context);
      final title = TitleFit.of(
        ruler,
        widget.book.title,
        _wide,
        wider: room.maxWidth,
      );
      ruler.dispose();
      final badge = widget.badge(context, _tale).join(', ');
      final first = widget.first(context, _tale);
      final second = widget.second(context, _tale);
      double line(double size) => scale.scale(size) * 1.26;
      final taken =
          (badge.isEmpty ? 0 : line(_badge) + 12 + 10) +
          title.height +
          12 +
          (first.isEmpty ? 0 : line(_facts)) +
          14 +
          (second.isEmpty ? 0 : line(_about) + 14);
      final lines = ((room.maxHeight - taken) / (scale.scale(_about) * _open))
          .floor()
          .clamp(0, widget.most);
      return OverflowBox(
        alignment: AlignmentDirectional.bottomStart,
        minHeight: 0,
        maxHeight: double.infinity,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            if (badge.isNotEmpty) ...[
              _Badge(badge, _badge, widget.mark),
              gap(10),
            ],
            title.widget(widget.book.title),
            gap(12),
            if (first.isNotEmpty)
              text(
                first.join(' \u00b7 '),
                _facts,
                weight: FontWeight.w600,
                tracking: -.3,
                lines: 1,
              ),
            if (_tale.about case final about? when lines > 0) ...[
              gap(14),
              SizedBox(
                width: _aboutWide,
                child: text(
                  about,
                  _about,
                  height: _open,
                  tracking: -.2,
                  color: ink.withValues(alpha: .82),
                  lines: lines,
                ),
              ),
            ],
            if (second.isNotEmpty) ...[
              gap(14),
              text(
                second.join(' \u00b7 '),
                _about,
                weight: FontWeight.w600,
                tracking: -.2,
                color: ink.withValues(alpha: .9),
                lines: 1,
              ),
            ],
          ],
        ),
      );
    },
  );
}

class _Badge extends StatelessWidget {
  const _Badge(this.line, this.size, this.mark);
  final String line;
  final IconData? mark;
  final double size;

  @override
  Widget build(BuildContext context) => Container(
    padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
    decoration: BoxDecoration(
      color: Tones.of(context).ink.withValues(alpha: .17),
      borderRadius: BorderRadius.circular(12),
    ),
    child: Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 10,
      children: [
        if (mark case final sign?)
          WpGlyph(sign, size: size, color: Tones.of(context).ink),
        Flexible(
          child: text(
            line,
            size,
            weight: FontWeight.w600,
            tracking: -.2,
            lines: 1,
          ),
        ),
      ],
    ),
  );
}

class TitleFit {
  const TitleFit._(this.size, this.lines, this.height);
  factory TitleFit.of(
    TextRuler ruler,
    String title,
    double room, {
    double? wider,
    List<double> once = const [124, 112, 100, 88],
    List<double> twice = const [84, 72, 62],
    List<double> thrice = const [54, 46],
  }) {
    double tall(double size, String words, double room) => ruler.height(
      words,
      size,
      room: room,
      weight: FontWeight.w700,
      tracking: -size * .036,
      height: 1.02,
    );
    for (final size in once) {
      final one = tall(size, 'A', room);
      if (tall(size, title, room) <= one * 1.2) {
        return TitleFit._(size, 1, one);
      }
    }
    final full = wider ?? room;
    for (final size in twice) {
      final two = tall(size, 'A', full) * 2;
      if (tall(size, title, full) <= two * 1.1) {
        return TitleFit._(size, 2, tall(size, title, full));
      }
    }
    for (final size in thrice) {
      final three = tall(size, 'A', full) * 3;
      if (tall(size, title, full) <= three * 1.1) {
        return TitleFit._(size, 3, tall(size, title, full));
      }
    }
    return TitleFit._(thrice.last, 3, tall(thrice.last, 'A', full) * 3);
  }
  final double size, height;
  final int lines;

  Widget widget(String title, {TextAlign? align}) => Semantics(
    header: true,
    child: text(
      title,
      size,
      weight: FontWeight.w700,
      tracking: -size * .036,
      height: 1.02,
      align: align,
      lines: lines,
    ),
  );
}

class GoesWithScroll extends StatelessWidget {
  const GoesWithScroll({
    required this.child,
    this.from = 260,
    this.over = 420,
    super.key,
  });
  final Widget child;
  final double from, over;

  @override
  Widget build(BuildContext context) {
    final scroll = Scrollable.maybeOf(context, axis: Axis.vertical)?.position;
    return scroll == null
        ? child
        : ListenableBuilder(
            listenable: scroll,
            builder: (context, child) => Opacity(
              opacity: scroll.hasPixels
                  ? (1 - (scroll.pixels - from) / over).clamp(0, 1)
                  : 1,
              child: child,
            ),
            child: child,
          );
  }
}
