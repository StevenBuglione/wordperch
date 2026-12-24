import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_button.dart';
import '../../ui/riding_title.dart';
import '../../ui/scroll_value.dart';
import '../../ui/small_title.dart';
import '../../ui/top_row.dart';
import '../../ui/wp_glyph.dart';
import 'books.dart';
import 'groups.dart';
import 'jackets.dart';
import 'pieces.dart';

class GroupTop extends StatelessWidget {
  const GroupTop(this.title, {this.sorts, super.key});
  final String title;
  final List<String>? sorts;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(16, 6, 16, 3),
    child: BarRow(
      leading: GlassSurface(
        child: circle(
          'Back',
          Icons.arrow_back_ios_new,
          () => Navigator.maybePop(context),
          flat: true,
        ),
      ),
      title: ArrivingTitle(
        SmallTitle(title, shrinks: true),
        under: PhoneChrome.statusOf(context) + 40,
      ),
      trailing: switch (sorts) {
        final names? => _Sorts(names),
        null => null,
      },
    ),
  );
}

class _Sorts extends StatelessWidget {
  const _Sorts(this.names);
  final List<String> names;

  @override
  Widget build(BuildContext context) => GlassMenuButton<String>(
    label: 'Sort',
    choose: (_) {},
    items: [
      for (final (i, name) in names.indexed)
        GlassMenuItem(name, name, null, checked: i == 0),
    ],
    child: GlassSurface(
      child: SizedBox.square(
        dimension: 44,
        child: Center(
          child: WpGlyph(Icons.tune, size: 22, color: Tones.of(context).ink),
        ),
      ),
    ),
  );
}

class GroupWash extends StatelessWidget {
  const GroupWash(this.book, {required this.child, super.key});
  final FrontBook? book;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final canvas = Tones.of(context).canvas;
    final source = book;
    if (source == null) return ColoredBox(color: canvas, child: child);
    final tint = JacketScope.tint(context, source);
    return DecoratedBox(
      decoration: BoxDecoration(
        gradient: LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [tint, Color.lerp(tint, canvas, .55)!, canvas],
          stops: const [0, .34, .72],
        ),
      ),
      child: child,
    );
  }
}

class PersonName extends StatelessWidget {
  const PersonName(
    this.author,
    this.size, {
    this.lines,
    this.strong = FontWeight.w600,
    super.key,
  });
  final FrontAuthor author;
  final double size;
  final int? lines;
  final FontWeight strong;

  @override
  Widget build(BuildContext context) {
    TextStyle style(FontWeight weight) => type(
      size,
      book: true,
      optical: true,
      weight: weight,
      height: 1.1,
      tracking: -size * .014,
      color: Tones.of(context).ink,
    );
    return Text.rich(
      TextSpan(
        children: [
          if (author.first.isNotEmpty)
            TextSpan(text: '${author.first} ', style: style(FontWeight.w400)),
          TextSpan(text: author.last, style: style(strong)),
        ],
      ),
      maxLines: lines,
      overflow: lines == null ? null : TextOverflow.ellipsis,
    );
  }
}

class OrderLine extends StatelessWidget {
  const OrderLine(this.series, {this.height = 5, super.key});
  final FrontSeries series;
  final double height;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final all = series.ordered;
    if (all.length > 14) {
      return PlaceLine(100 * series.read ~/ series.books.length);
    }
    return Row(
      spacing: 4,
      children: [
        for (final volume in all)
          Expanded(
            child: Container(
              height: height,
              alignment: AlignmentDirectional.centerStart,
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(height),
                color: switch (volume.book?.state) {
                  Shelved.finished => ink.withValues(alpha: .82),
                  null => null,
                  _ => ink.withValues(alpha: .18),
                },
                border: volume.book == null
                    ? Border.all(color: ink.withValues(alpha: .3), width: .8)
                    : null,
              ),
              child: volume.book?.state == Shelved.reading
                  ? FractionallySizedBox(
                      widthFactor: volume.book!.percent / 100,
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          color: readingGold(context),
                          borderRadius: BorderRadius.circular(height),
                        ),
                        child: SizedBox(height: height),
                      ),
                    )
                  : null,
            ),
          ),
      ],
    );
  }
}

class ArrivingRail extends StatelessWidget {
  const ArrivingRail(this.scroll, {required this.after, super.key});
  final ScrollController? scroll;
  final double after;

  @override
  Widget build(BuildContext context) {
    final moving = scroll;
    if (moving == null) return const LetterRail();
    return ScrollValue<bool>(
      source: moving,
      read: () => moving.positions.length == 1 && moving.offset > after,
      child: const LetterRail(),
      builder: (_, here, child) => IgnorePointer(
        ignoring: !here,
        child: AnimatedOpacity(
          opacity: here ? 1 : 0,
          duration: motion(context, 180),
          child: child,
        ),
      ),
    );
  }
}

class LetterRail extends StatelessWidget {
  const LetterRail({super.key});

  @override
  Widget build(BuildContext context) => MediaQuery.withNoTextScaling(
    child: Column(
      children: [
        for (final letter in 'ABCDEFGHIJKLMNOPQRSTUVWXYZ#'.split(''))
          text(
            letter,
            11,
            weight: FontWeight.w600,
            color: Tones.of(context).accent,
            height: 1.36,
          ),
      ],
    ),
  );
}

class Letter extends StatelessWidget {
  const Letter(this.letter, {super.key});
  final String letter;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(pageEdge, 18, pageEdge, 2),
    child: Semantics(
      header: true,
      child: text(letter, 20, weight: FontWeight.w700, color: quiet(context)),
    ),
  );
}

class ListTitle extends StatelessWidget {
  const ListTitle(this.title, this.note, {super.key});
  final String title, note;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(pageEdge, 8, pageEdge, 22),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        LargeTitle(
          Semantics(
            header: true,
            child: text(title, 34, weight: FontWeight.w700, tracking: -.9),
          ),
        ),
        text(note, 15, color: quiet(context), tracking: -.2),
      ],
    ),
  );
}

String plural(int count, String one) => '$count $one${count == 1 ? '' : 's'}';
