import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import 'group_parts.dart';
import 'groups.dart';
import 'jackets.dart';
import 'pieces.dart';

class FrontAuthors extends StatelessWidget {
  const FrontAuthors({this.scroll, super.key});
  final ScrollController? scroll;

  static Map<String, List<FrontAuthor>> get _letters {
    final found = <String, List<FrontAuthor>>{};
    for (final author in shelfAuthors) {
      (found[author.last[0]] ??= []).add(author);
    }
    return found;
  }

  @override
  Widget build(BuildContext context) => ColoredBox(
    color: Tones.of(context).canvas,
    child: Stack(
      children: [
        ReachTop(
          heading: const GroupTop(
            'Authors',
            sorts: ['Last name', 'First name', 'Most books'],
          ),
          (context, status) => ListView(
            controller: scroll,
            clipBehavior: Clip.none,
            padding: EdgeInsets.only(
              top: status,
              bottom: PhoneChrome.clearanceOf(context) + 24,
            ),
            children: [
              const ListTitle('Authors', '2,358 on your shelf'),
              const Heading('You’re reading'),
              const _Reading(),
              gap(38),
              const Heading('Most on your shelf'),
              TilePairs([for (final author in mostRead) _Many(author)]),
              gap(22),
              for (final MapEntry(:key, :value) in _letters.entries) ...[
                Letter(key),
                for (final (i, author) in value.indexed)
                  _Person(author, last: i == value.length - 1),
              ],
            ],
          ),
        ),
        PositionedDirectional(
          end: 3,
          top: 190,
          child: ArrivingRail(scroll, after: 300),
        ),
      ],
    ),
  );
}

class _Reading extends StatelessWidget {
  const _Reading();

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    scrollDirection: Axis.horizontal,
    clipBehavior: Clip.none,
    padding: const EdgeInsets.symmetric(horizontal: pageEdge),
    child: IntrinsicHeight(
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 12,
        children: [
          for (final author in [linden, ...readingAuthors]) _Now(author),
        ],
      ),
    ),
  );
}

class _Now extends StatelessWidget {
  const _Now(this.author);
  final FrontAuthor author;

  @override
  Widget build(BuildContext context) {
    final book = author.reading!;
    final shown = [book, ...author.books.where((b) => b != book)].take(3);
    return SizedBox(
      width: author.books.length > 1 ? 292 : 196,
      child: Panel(
        name: '${author.name}, reading ${book.title}',
        fill: JacketScope.tint(context, book),

        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              spacing: 10,
              children: [
                for (final (i, one) in shown.indexed)
                  SeatedCover(one, i == 0 ? 138 : 98),
              ],
            ),
            gap(16),
            PersonName(author, 26),
            gap(5),
            text(
              author.books.length > 1
                  ? '${author.books.length} books, ${author.read} finished'
                  : book.title,
              15,
              tracking: -.2,
              color: quietOnTint(context),
            ),
          ],
        ),
      ),
    );
  }
}

class _Many extends StatelessWidget {
  const _Many(this.author);
  final FrontAuthor author;

  @override
  Widget build(BuildContext context) => Panel(
    name: '${author.name}, ${author.books.length} books',
    radius: 20,
    padding: const EdgeInsets.fromLTRB(15, 13, 13, 13),
    child: SizedBox(
      height: tileHeight(context, 124),
      width: double.infinity,
      child: Stack(
        children: [
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              PersonName(author, 20, lines: 2),
              gap(2),
              text(
                plural(author.books.length, 'book'),
                15,
                color: quiet(context),
                tracking: -.2,
              ),
            ],
          ),
          PositionedDirectional(
            end: 0,
            bottom: 0,
            child: CoverPile(author.books, 74, step: 12),
          ),
        ],
      ),
    ),
  );
}

class _Person extends StatelessWidget {
  const _Person(this.author, {required this.last});
  final FrontAuthor author;
  final bool last;

  @override
  Widget build(BuildContext context) {
    final only = author.books.length == 1 ? author.books.first : null;
    return Press(
      '${author.name}, ${plural(author.books.length, 'book')}',
      () {},
      Container(
        margin: const EdgeInsetsDirectional.only(start: pageEdge, end: 28),
        padding: const EdgeInsets.symmetric(vertical: 8),
        constraints: const BoxConstraints(minHeight: 62),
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
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  PersonName(author, 20, lines: 2),
                  text(
                    only?.title ?? _standing(author),
                    15,
                    lines: 1,
                    color: quiet(context),
                    tracking: -.2,
                  ),
                ],
              ),
            ),
            if (!largeText(context))
              Row(
                crossAxisAlignment: CrossAxisAlignment.end,
                spacing: 5,
                children: [
                  for (final book in author.books.take(3).toList().reversed)
                    SeatedCover(book, 46),
                ],
              ),
          ],
        ),
      ),
      radius: 12,
      grow: false,
    );
  }

  static String _standing(FrontAuthor author) => [
    plural(author.books.length, 'book'),
    if (author.reading != null)
      'reading one now'
    else if (author.read > 0)
      '${author.read} finished',
  ].join(', ');
}
