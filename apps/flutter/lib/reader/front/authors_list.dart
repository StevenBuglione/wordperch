import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../kit.dart';
import '../../ui/text_ruler.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'cover_faces.dart';
import 'parts.dart';
import 'portrait.dart';
import 'seated_cover.dart';

class ReadingAuthors extends StatelessWidget {
  const ReadingAuthors(this.session, this.authors, this.open, {super.key});
  final LibrarySession session;
  final List<CollectionRef> authors;
  final ValueChanged<CollectionRef> open;

  @override
  Widget build(BuildContext context) => authors.length == 1
      ? Padding(
          padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          child: _Now(session, authors.single, open, wide: true),
        )
      : SingleChildScrollView(
          scrollDirection: Axis.horizontal,
          clipBehavior: Clip.none,
          padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
          child: IntrinsicHeight(
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 12,
              children: [
                for (final author in authors) _Now(session, author, open),
              ],
            ),
          ),
        );
}

class _Now extends StatelessWidget {
  const _Now(this.session, this.author, this.open, {this.wide = false});
  final LibrarySession session;
  final CollectionRef author;
  final ValueChanged<CollectionRef> open;
  final bool wide;

  @override
  Widget build(BuildContext context) {
    final book = author.covers.first;
    final count = author.count ?? 1;
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        AuthorName(author.name, PhoneText.heading.size),
        gap(4),
        Builder(
          builder: (context) => text(
            count > 1 || !book.named
                ? [
                    bookCount(context, count),
                    if (author.read > 0)
                      context.words.libraryAuthorFinishedCount(author.read),
                  ].join(', ')
                : book.title,
            PhoneText.second.size,
            tracking: -.2,
            color: quietOnTint(context),
          ),
        ),
      ],
    );
    return SizedBox(
      width: wide
          ? double.infinity
          : count > 1
          ? 292
          : 232,
      child: CoverTinted(
        session,
        book,
        (context, tint) => FrontPanel(
          [
            author.name,
            if (book.named) context.words.libraryReadingThis(book.title),
          ].join(', '),
          () => open(author),
          fill: tint,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              SizedBox(
                height: 138,
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.end,
                  spacing: 10,
                  children: [
                    for (final (i, one) in author.covers.take(3).indexed)
                      SeatedCover(
                        session,
                        one,
                        i == 0 ? 138 : 98,
                        widest: i == 0 ? 104 : 66,
                      ),
                  ],
                ),
              ),
              gap(16),
              PortraitFace(
                session,
                author.id,
                author.portrait,
                54,
                otherwise: words,
                around: (face) => largeText(context)
                    ? Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        spacing: 12,
                        children: [face, words],
                      )
                    : Row(
                        spacing: 12,
                        children: [
                          face,
                          Expanded(child: words),
                        ],
                      ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class AuthorName extends StatelessWidget {
  const AuthorName(this.name, this.size, {this.lines, super.key});
  final String name;
  final double size;
  final int? lines;

  static const row = 1.2;
  static FontWeight weight(double size) =>
      size < PhoneText.heading.size ? FontWeight.w600 : FontWeight.w700;
  static double tracking(double size) =>
      -size * (size < PhoneText.heading.size ? .02 : .03);

  @override
  Widget build(BuildContext context) => text(
    name,
    size,
    optical: true,
    weight: weight(size),
    height: size < PhoneText.heading.size ? row : 1.1,
    tracking: tracking(size),
    color: Tones.of(context).ink,
    lines: lines,
  );
}

class MostAuthors extends StatelessWidget {
  const MostAuthors(this.session, this.authors, this.open, {super.key});
  final LibrarySession session;
  final List<CollectionRef> authors;
  final ValueChanged<CollectionRef> open;

  @override
  Widget build(BuildContext context) => TilePairs([
    for (final author in authors) _Many(session, author, () => open(author)),
  ]);
}

class _Many extends StatelessWidget {
  const _Many(this.session, this.author, this.open);
  final LibrarySession session;
  final CollectionRef author;
  final VoidCallback open;

  double _tall(BuildContext context) {
    final ruler = TextRuler(context);
    double name(int lines) => ruler.height(
      author.name,
      PhoneText.body.size,
      room: (pageRoom(context, 12) / 2) - 28,
      weight: AuthorName.weight(PhoneText.body.size),
      height: AuthorName.row,
      tracking: AuthorName.tracking(PhoneText.body.size),
      lines: lines,
    );
    final more = name(4) - name(2);
    ruler.dispose();
    return 124 + more;
  }

  @override
  Widget build(BuildContext context) {
    final count = author.count ?? author.covers.length;
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        AuthorName(author.name, PhoneText.body.size, lines: 4),
        gap(2),
        text(
          bookCount(context, count),
          PhoneText.second.size,
          color: quiet(context),
          tracking: -.2,
        ),
      ],
    );
    final pile = PortraitFace(
      session,
      author.id,
      author.portrait,
      72,
      otherwise: CoverPile(session, author.covers, 74, step: 12),
      around: (face) => SizedBox(
        width: 118,
        height: 78,
        child: Stack(
          alignment: AlignmentDirectional.bottomStart,
          children: [
            CoverPile(session, author.covers.take(2).toList(), 74, step: 10),
            PositionedDirectional(end: 0, bottom: 0, child: face),
          ],
        ),
      ),
    );
    return FrontPanel(
      '${author.name}, ${bookCount(context, count)}',
      open,
      radius: UiCorner.lifted,
      padding: const EdgeInsets.fromLTRB(15, 13, 13, 13),
      child: largeText(context)
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                words,
                gap(10),
                Align(alignment: AlignmentDirectional.centerEnd, child: pile),
              ],
            )
          : Container(
              constraints: BoxConstraints(minHeight: _tall(context)),
              width: double.infinity,
              child: Stack(
                children: [
                  words,
                  PositionedDirectional(end: 0, bottom: 0, child: pile),
                ],
              ),
            ),
    );
  }
}

class WriterRow extends StatelessWidget {
  const WriterRow(
    this.session,
    this.author,
    this.open, {
    this.last = false,
    super.key,
  });
  final LibrarySession session;
  final CollectionRef author;
  final VoidCallback open;
  final bool last;

  static const _start = UiEdge.page, _end = 28.0, _seat = 33.0;

  static double _covers(CollectionRef author) {
    final count = author.covers.take(3).length;
    return count == 0 ? 0 : count * _seat + (count - 1) * 5 + 10;
  }

  static bool _large(TextScaler scaler) => scaler.scale(10) > 14;
  static bool _giant(TextScaler scaler) => scaler.scale(17) > 36;
  static int _standingLines(TextScaler scaler) => _giant(scaler)
      ? 4
      : _large(scaler)
      ? 2
      : 1;

  static double extent(
    TextRuler ruler,
    CollectionRef author, {
    required double width,
    required String standing,
  }) {
    final scaler = ruler.scaler;
    final room = width - _start - _end - (_large(scaler) ? 0 : _covers(author));
    final words =
        ruler.height(
          author.name,
          PhoneText.body.size,
          room: room,
          weight: AuthorName.weight(PhoneText.body.size),
          height: AuthorName.row,
          tracking: AuthorName.tracking(PhoneText.body.size),
          lines: _giant(scaler) ? 3 : 2,
        ) +
        ruler.height(
          standing,
          PhoneText.second.size,
          room: room,
          tracking: -.2,
          lines: _standingLines(scaler),
        );
    return words + 16.5 < 62 ? 62 : words + 16.5;
  }

  static String standing(BuildContext context, CollectionRef author) {
    final count = author.count ?? author.covers.length;
    final only = count == 1 ? author.covers.firstOrNull : null;
    if (only != null && only.named) return only.title;
    return [
      bookCount(context, count),
      if (author.status == 'reading')
        context.words.libraryReadingOneNow
      else if (author.read > 0)
        context.words.libraryAuthorFinishedCount(author.read),
    ].join(', ');
  }

  @override
  Widget build(BuildContext context) {
    final giant = giantText(context), line = standing(context, author);
    return Press(
      '${author.name}, $line',
      open,
      Container(
        margin: const EdgeInsetsDirectional.only(start: _start, end: _end),
        decoration: BoxDecoration(
          border: last ? null : Border(bottom: hairline(context)),
        ),
        child: Row(
          children: [
            Expanded(
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  AuthorName(
                    author.name,
                    PhoneText.body.size,
                    lines: giant ? 3 : 2,
                  ),
                  text(
                    line,
                    PhoneText.second.size,
                    lines: _standingLines(MediaQuery.textScalerOf(context)),
                    color: quiet(context),
                    tracking: -.2,
                  ),
                ],
              ),
            ),
            if (!largeText(context))
              SizedBox(
                width: _covers(author),
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.end,
                  crossAxisAlignment: CrossAxisAlignment.end,
                  mainAxisSize: MainAxisSize.min,
                  spacing: 5,
                  children: [
                    for (final book in author.covers.take(3).toList().reversed)
                      SeatedCover(session, book, 46, widest: _seat),
                  ],
                ),
              ),
          ],
        ),
      ),
      radius: UiCorner.cell,
      grow: false,
    );
  }
}
