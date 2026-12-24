import 'package:material_ui/material_ui.dart';

import '../../domain/person_name.dart';
import '../../kit.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_button.dart';
import '../../ui/riding_title.dart';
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
  const GroupWash(
    this.book, {
    required this.child,
    this.below = false,
    super.key,
  });
  final bool below;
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
          colors: [
            if (below) ...[canvas, canvas],
            tint,
            Color.lerp(tint, canvas, .55)!,
            canvas,
          ],
          stops: below ? const [0, .16, .46, .66, .9] : const [0, .34, .72],
        ),
      ),
      child: child,
    );
  }
}

class WriterName extends StatelessWidget {
  const WriterName(
    this.name,
    this.size, {
    this.lines,
    this.strong = FontWeight.w600,
    super.key,
  });
  final PersonName name;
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
    final usual = style(FontWeight.w400);
    return Text.rich(
      TextSpan(
        children: [
          TextSpan(text: name.before, style: usual),
          TextSpan(text: name.key, style: name.sure ? style(strong) : usual),
          TextSpan(text: name.after, style: usual),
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
