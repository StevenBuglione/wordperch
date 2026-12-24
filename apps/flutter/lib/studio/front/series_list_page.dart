import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import 'books.dart';
import 'group_parts.dart';
import 'groups.dart';
import 'jackets.dart';
import 'pieces.dart';

class FrontSeriesList extends StatelessWidget {
  const FrontSeriesList({this.scroll, super.key});
  final ScrollController? scroll;

  static Map<String, List<FrontSeries>> get _letters {
    final found = <String, List<FrontSeries>>{};
    for (final series in shelfSeries) {
      final name = series.name.replaceFirst(RegExp('^(The|A|An) '), '');
      (found[name[0]] ??= []).add(series);
    }
    return Map.fromEntries(
      found.entries.toList()..sort((a, b) => a.key.compareTo(b.key)),
    );
  }

  @override
  Widget build(BuildContext context) => ColoredBox(
    color: Tones.of(context).canvas,
    child: Stack(
      children: [
        ReachTop(
          heading: const GroupTop(
            'Series',
            sorts: ['Name', 'Author', 'Most books'],
          ),
          (context, status) => ListView(
            controller: scroll,
            clipBehavior: Clip.none,
            padding: EdgeInsets.only(
              top: status,
              bottom: PhoneChrome.clearanceOf(context) + 24,
            ),
            children: [
              const ListTitle('Series', '338 on your shelf'),
              const Heading('In progress'),
              for (final series in openSeries) ...[_Open(series), gap(12)],
              gap(14),
              for (final MapEntry(:key, :value) in _letters.entries) ...[
                Letter(key),
                for (final (i, series) in value.indexed)
                  _Row(series, last: i == value.length - 1),
              ],
            ],
          ),
        ),
        PositionedDirectional(
          end: 3,
          top: 190,
          child: ArrivingRail(scroll, after: 200),
        ),
      ],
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
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        spacing: 16,
        children: [
          CoverPile(series.front, 112, step: 10),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(
                  series.name,
                  20,
                  weight: FontWeight.w700,
                  tracking: -.5,
                  height: 1.15,
                  lines: 3,
                ),
                gap(4),
                text(
                  _next,
                  15,
                  color: quietOnTint(context),
                  tracking: -.2,
                  height: 1.2,
                  lines: 3,
                ),
                gap(14),
                OrderLine(series),
              ],
            ),
          ),
        ],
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
      child: Row(
        children: [
          SizedBox(
            width: 80,
            height: 92,
            child: Align(
              alignment: AlignmentDirectional.centerStart,
              child: CoverPile(series.front, 72, step: 8),
            ),
          ),
          gap(12),
          Expanded(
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
                  text(
                    series.name,
                    17,
                    weight: FontWeight.w600,
                    tracking: -.35,
                    height: 1.2,
                    lines: 2,
                  ),
                  gap(2),
                  text(
                    series.author,
                    15,
                    color: quiet(context),
                    tracking: -.2,
                    lines: 1,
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
        ],
      ),
    ),
    radius: 12,
    grow: false,
  );
}
