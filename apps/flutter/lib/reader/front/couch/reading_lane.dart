import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../domain/cover_title.dart';
import '../../../kit.dart';
import '../../../ui/book_cloth.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/lane.dart';
import '../../../ui/couch/standing.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../seated_cover.dart';
import 'here_time.dart';
import 'hold_hint.dart';
import 'hold_menu.dart';
import 'linked_cover.dart';
import 'look.dart';
import 'poster.dart';

class ReadingLane extends StatelessWidget {
  const ReadingLane(
    this.session,
    this.title,
    this.books, {
    required this.start,
    required this.open,
    this.memory = 'tv-reading',
    this.first = false,
    this.why,
    super.key,
  });
  final LibrarySession session;
  final String title;
  final List<CatalogBook> books;
  final BookAction start, open;
  final Object memory;
  final bool first;
  final List<String>? why;

  static const card = Size(320, 228);

  static double widthIn(BuildContext context) =>
      card.width *
      (MediaQuery.textScalerOf(context).scale(24) / 24).clamp(1.0, 1.4);

  @override
  Widget build(BuildContext context) => CouchBand(
    room: 92,
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        CouchHeading(title, under: 14),
        CouchShelf(
          memory: memory,
          first: first,
          count: books.length,
          id: (i) => books[i].id,
          width: widthIn(context),
          height: card.height,
          name: (i) => [
            books[i].title,
            ?(why?[i] ?? books[i].author),
            if (books[i].silent) context.words.couchCannotPlay,
          ].join(', '),
          open: (i) => (books[i].silent ? open : start)(books[i]),
          hold: (cell, i) => showHoldMenu(cell, session, books[i], open),
          cell: (context, i) => HoldHint(
            session,
            child: ReadingCard(session, books[i], why: why?[i]),
          ),
        ),
      ],
    ),
  );
}

class ReadingCard extends StatelessWidget {
  const ReadingCard(this.session, this.book, {this.why, super.key});
  final String? why;
  final LibrarySession session;
  final CatalogBook book;

  static const _cover = 172.0;

  Widget _here(BuildContext context) {
    if (book.silent) {
      return HereLine(
        HereTime(context.words.couchCannotPlay, 0),
        bar: Size.zero,
        icon: Icons.info_outline,
      );
    }
    final here = HereTime.of(context, book, brief: true);
    return here != null && here.time == null
        ? HereLine(here, bar: Size.zero, timeless: context.words.couchContinue)
        : HereLine(here);
  }

  @override
  Widget build(BuildContext context) {
    final cover = CoverRef.of(book);
    final size = MediaQuery.textScalerOf(context).scale(24);
    final large = size > 28, told = why != null;
    return PosterFrame(
      width: ReadingLane.widthIn(context),
      height: ReadingLane.card.height,
      child: Stack(
        fit: StackFit.expand,
        children: [
          ColoredBox(
            color: BookCloth.of(book.title).ground,
            child: cover.drawn
                ? null
                : SoftCover(session, cover, light: .66, fit: BoxFit.cover),
          ),
          const DecoratedBox(
            decoration: BoxDecoration(
              gradient: LinearGradient(
                begin: Alignment.bottomCenter,
                end: Alignment.topCenter,
                colors: [
                  Color(0xb8000000),
                  Color(0x73000000),
                  Color(0x1f000000),
                ],
                stops: [0, .5, 1],
              ),
            ),
          ),
          Padding(
            padding: const EdgeInsetsDirectional.fromSTEB(20, 28, 14, 24),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              spacing: 18,
              children: [
                SizedBox(
                  height: _cover,
                  child: Center(
                    child: LinkedCover(
                      session,
                      cover,
                      corner: 4,
                      child: Standing(
                        false,
                        child: SeatedCover(session, cover, _cover, widest: 128),
                      ),
                    ),
                  ),
                ),
                Expanded(
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: told ? 5 : 9,
                    children: [
                      if (why case final line?)
                        text(
                          line,
                          20,
                          weight: FontWeight.w600,
                          tracking: -.2,
                          color: Tones.of(context).ink.withValues(alpha: .74),
                          lines: large ? 1 : 2,
                        ),
                      text(
                        coverTitle(book.title),
                        24,
                        weight: FontWeight.w600,
                        tracking: -.3,
                        height: 1.15,
                        lines: told && size > 38
                            ? 1
                            : large || told
                            ? 2
                            : 3,
                      ),
                      if (why == null)
                        _here(context)
                      else if (book.silent)
                        _here(context)
                      else if (Standing.of(context))
                        const HereLine(null),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
