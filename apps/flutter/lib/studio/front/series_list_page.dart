import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/eased_text.dart';
import '../../ui/whole_words.dart';
import 'books.dart';
import 'giant_rows.dart';
import 'group_parts.dart';
import 'groups.dart';
import 'jackets.dart';
import 'letter_rail.dart';
import 'pieces.dart';

class FrontSeriesList extends StatelessWidget {
  const FrontSeriesList({this.scroll, this.shelf, super.key});
  final ScrollController? scroll;
  final FrontShelf? shelf;

  FrontShelf get _shelf => shelf ?? usualShelf;
  bool get _few => _shelf.series.length < LetteredList.enough;

  Map<String, List<FrontSeries>> get _letters {
    final found = <String, List<FrontSeries>>{};
    for (final series in _shelf.series) {
      final name = titleOrder(series.name);
      (found[name[0]] ??= []).add(series);
    }
    return Map.fromEntries(
      found.entries.toList()..sort((a, b) => a.key.compareTo(b.key)),
    );
  }

  @override
  Widget build(BuildContext context) => EasedText(
    ColoredBox(
      color: Tones.of(context).canvas,
      child: LetteredList(
        heading: const GroupTop(
          'Series',
          sorts: ['Name', 'Author', 'Most books'],
        ),
        scroll: scroll,
        railAfter: 200,
        groups: {
          for (final MapEntry(:key, :value) in _letters.entries)
            key: [
              for (final series in value)
                _Row(
                  series,
                  last: _few
                      ? series == _letters.values.last.last
                      : series == value.last,
                ),
            ],
        },
        lead: [
          ListTitle(
            'Series',
            '${_shelf.sets ?? _shelf.series.length} on your shelf',
          ),
          if (_shelf.open.isNotEmpty) ...[
            const Heading('In progress'),
            for (final series in _shelf.open) ...[_Open(series), gap(12)],
          ],
          gap(14),
        ],
      ),
    ),
  );
}

class _Open extends StatelessWidget {
  const _Open(this.series);
  final FrontSeries series;

  String get _next {
    final next = series.next!;
    final book = next.book!;
    return book.state == Shelved.reading
        ? 'Reading ${book.title}'
        : 'Next, ${book.title}';
  }

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsetsDirectional.only(start: pageEdge, end: pageEdge),
    child: Panel(
      name: series.name,
      radius: 22,
      fill: JacketScope.tint(context, series.next!.book!),
      padding: const EdgeInsets.all(16),
      child: BesideOrBelow(
        CoverPile(series.front, 112, step: 10),
        gap: 16,
        alignment: CrossAxisAlignment.end,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            WholeWords(
              series.name,
              20,
              room: pageRoom(context, giantText(context) ? 32 : 148),
              weight: FontWeight.w700,
              tracking: -.5,
              height: 1.15,
              lines: 3,
            ),
            gap(4),
            WholeWords(
              _next,
              15,
              room: pageRoom(context, giantText(context) ? 32 : 148),
              color: quietOnTint(context),
              tracking: -.2,
              lines: 3,
            ),
            gap(14),
            OrderLine(series),
          ],
        ),
      ),
    ),
  );
}

class _Row extends StatelessWidget {
  const _Row(this.series, {required this.last});
  final FrontSeries series;
  final bool last;

  @override
  Widget build(BuildContext context) => Press(
    '${series.name}, ${plural(series.books.length, 'book')}',
    () {},
    Padding(
      padding: const EdgeInsetsDirectional.only(start: pageEdge, end: 28),
      child: BesideOrBelow(
        SizedBox(
          width: 80,
          height: 92,
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            child: CoverPile(series.front, 72, step: 8),
          ),
        ),
        child: Container(
          constraints: const BoxConstraints(minHeight: 92),
          padding: const EdgeInsets.symmetric(vertical: 8),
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
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              WholeWords(
                series.name,
                17,
                room: pageRoom(context, giantText(context) ? 8 : 100),
                weight: FontWeight.w600,
                tracking: -.35,
                lines: 2,
              ),
              gap(2),
              text(
                series.author,
                15,
                color: quiet(context),
                tracking: -.2,
                lines: giantText(context) ? 2 : 1,
              ),
              gap(8),
              if (series.begun)
                OrderLine(series, height: 4)
              else
                text(
                  plural(series.books.length, 'book'),
                  13,
                  color: quiet(context),
                ),
            ],
          ),
        ),
      ),
    ),
    radius: 12,
    grow: false,
  );
}
