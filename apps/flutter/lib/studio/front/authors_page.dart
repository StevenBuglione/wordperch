import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/eased_text.dart';
import 'group_parts.dart';
import 'groups.dart';
import 'jackets.dart';
import 'letter_rail.dart';
import 'lives.dart';
import 'pieces.dart';
import 'portrait.dart';

class FrontAuthors extends StatelessWidget {
  const FrontAuthors({this.scroll, this.people, this.shelf, super.key});
  final ScrollController? scroll;
  final List<FrontAuthor>? people;
  final FrontShelf? shelf;

  FrontShelf get _shelf => shelf ?? usualShelf;
  List<FrontAuthor> get _many => [
    for (final author in _shelf.many)
      if (!_shelf.reading.contains(author)) author,
  ];
  List<FrontAuthor> get _paired => _many.take(_many.length ~/ 2 * 2).toList();

  Map<String, List<Widget>> get _letters {
    final all = [...people ?? _shelf.people]
      ..sort(
        (a, b) =>
            a.filed.filed.toLowerCase().compareTo(b.filed.filed.toLowerCase()),
      );
    final found = <String, List<FrontAuthor>>{};
    for (final author in all) {
      (found[author.filed.letter] ??= []).add(author);
    }
    return {
      for (final letter in found.keys.toList()..sort(_lettersFirst))
        letter: [
          for (final author in found[letter]!)
            WriterRow(
              author,
              last: all.length < LetteredList.enough
                  ? author == all.last
                  : author == found[letter]!.last,
            ),
        ],
    };
  }

  static int _lettersFirst(String a, String b) => a == '#'
      ? 1
      : b == '#'
      ? -1
      : a.compareTo(b);

  @override
  Widget build(BuildContext context) => EasedText(
    ColoredBox(
      color: Tones.of(context).canvas,
      child: LetteredList(
        heading: const GroupTop(
          'Authors',
          sorts: ['Last name', 'First name', 'Most books'],
        ),
        scroll: scroll,
        railAfter: 300,
        groups: _letters,
        lead: [
          ListTitle('Authors', '${grouped(_shelf.authors)} on your shelf'),
          if (_shelf.reading.isNotEmpty) ...[
            const Heading('You’re reading'),
            _Reading(_shelf.reading),
          ],
          if (_many.length > 1) ...[
            if (_shelf.reading.isNotEmpty) gap(38),
            const Heading('Most on your shelf'),
            TilePairs([for (final author in _paired) _Many(author)]),
          ],
          gap(22),
        ],
      ),
    ),
  );
}

class _Reading extends StatelessWidget {
  const _Reading(this.authors);
  final List<FrontAuthor> authors;

  @override
  Widget build(BuildContext context) => authors.length == 1
      ? Padding(
          padding: const EdgeInsets.symmetric(horizontal: pageEdge),
          child: _Now(authors.single, wide: true),
        )
      : SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          clipBehavior: Clip.none,
          padding: const EdgeInsets.symmetric(horizontal: pageEdge),
          child: IntrinsicHeight(
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 12,
              children: [for (final author in authors) _Now(author)],
            ),
          ),
        );
}

class _Now extends StatelessWidget {
  const _Now(this.author, {this.wide = false});
  final bool wide;
  final FrontAuthor author;

  @override
  Widget build(BuildContext context) {
    final book = author.reading!;
    final face = Portraits.of(context, lives[author.name]?.portrait);
    final shown = [book, ...author.books.where((b) => b != book)].take(3);
    return SizedBox(
      width: wide
          ? double.infinity
          : author.books.length > 1
          ? 292
          : 232,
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
            Row(
              spacing: 12,
              children: [
                if (face case final picture?) RoundPortrait(picture, 54),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      WriterName(author.filed, face == null ? 26 : 24),
                      gap(4),
                      text(
                        author.books.length > 1
                            ? '${author.books.length} books, '
                                  '${author.read}\u00a0finished'
                            : book.title,
                        15,
                        tracking: -.2,
                        color: quietOnTint(context),
                      ),
                    ],
                  ),
                ),
              ],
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
      height: giantText(context) ? 300 : tileHeight(context, 124),
      width: double.infinity,
      child: Stack(
        children: [
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              WriterName(author.filed, 20, lines: giantText(context) ? 3 : 2),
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
            child: switch (Portraits.of(
              context,
              lives[author.name]?.portrait,
            )) {
              final picture? => SizedBox(
                width: 118,
                height: 78,
                child: Stack(
                  alignment: Alignment.bottomLeft,
                  children: [
                    CoverPile(author.books.take(2).toList(), 74, step: 10),
                    Positioned(
                      right: 0,
                      bottom: 0,
                      child: RoundPortrait(picture, 72),
                    ),
                  ],
                ),
              ),
              null => CoverPile(author.books, 74, step: 12),
            },
          ),
        ],
      ),
    ),
  );
}

class WriterRow extends StatelessWidget {
  const WriterRow(this.author, {this.last = false, super.key});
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
                  WriterName(
                    author.filed,
                    20,
                    lines: giantText(context) ? 3 : 2,
                  ),
                  text(
                    only?.title ?? _standing(author),
                    15,
                    lines: giantText(context) ? 2 : 1,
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
