import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../domain/portrait_place.dart';
import '../../../kit.dart';
import '../../collection_page.dart' show showGroup;
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../author_hero.dart';
import '../author_page.dart' show authorStanding, nextReason, orderLine;
import '../author_shelf.dart';
import '../fact_strip.dart';
import '../parts.dart';
import '../portrait.dart';
import '../reading_length.dart';
import '../seated_cover.dart';
import 'covers.dart';
import 'group_cells.dart';
import 'group_head.dart';
import 'look.dart';

class CouchAuthor extends StatelessWidget {
  const CouchAuthor(this.session, this.author, this.open, {super.key});
  final LibrarySession session;
  final CollectionDetail author;
  final BookAction open;

  @override
  Widget build(BuildContext context) =>
      AuthorPortraitWatch(session, author, (context, portrait) {
        final shelf = AuthorShelf(author, readingOrder: session.readingOrder);
        final next = shelf.next((book) => readingMinutes(context, book));
        return CouchPage(
          session,
          next?.book ?? shelf.books.firstOrNull,
          Builder(
            builder: (context) => CouchScroll([
              SliverToBoxAdapter(child: _head(context, shelf, next, portrait)),
              SliverList.list(children: _lanes(context, shelf, next)),
            ]),
          ),
          dim: .08,
        );
      });

  Widget _head(
    BuildContext context,
    AuthorShelf shelf,
    AuthorNext? next,
    SeenPortrait portrait,
  ) {
    final words = context.words;
    final book = next?.book;
    return GroupHead(
      author.name,
      picture: _picture(context, portrait, book ?? shelf.books.firstOrNull),
      under: authorStanding(context, shelf),
      about: author.biography?.text.trim(),
      aboutTitle: author.name,
      facts: [
        ?livedFact(context, author),
        ?readingTimeFact(context, shelf.books),
      ],
      line: next == null
          ? null
          : '${nextReason(words, next)}: ${next.book.title}',
      actions: [if (book != null) ReadBook(session, book, open)],
    );
  }

  Widget? _picture(
    BuildContext context,
    SeenPortrait portrait,
    CatalogBook? book,
  ) => switch (portrait.place) {
    PortraitPlace.across => Container(
      width: 400,
      height: GroupHead.tall,
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: tabFill(Tones.of(context)),
        borderRadius: BorderRadius.circular(UiCorner.sheet),
      ),
      child: switch (portrait.image) {
        final face? => PortraitImage(face, const Alignment(0, -.5)),
        null => null,
      },
    ),
    PortraitPlace.round => RoundPortrait(portrait.image, 340),
    PortraitPlace.none =>
      book == null
          ? null
          : ExcludeSemantics(
              child: SeatedCover(
                session,
                CoverRef.of(book),
                GroupHead.tall,
                widest: 400,
              ),
            ),
  };

  List<Widget> _lanes(
    BuildContext context,
    AuthorShelf shelf,
    AuthorNext? next,
  ) {
    final words = context.words;
    Widget room(Widget lane) => Padding(
      padding: const EdgeInsets.only(bottom: CouchSize.between),
      child: lane,
    );
    return [
      if (shelf.series.isNotEmpty)
        room(
          PileLane(session, words.librarySeries, [
            for (final one in shelf.series)
              (
                name: one.name,
                standing: one.order.begun
                    ? words.libraryFinishedOf(
                        one.order.read,
                        one.order.books.length,
                      )
                    : bookCount(context, one.order.books.length),
                books: [
                  for (final book in one.order.front.take(3)) CoverRef.of(book),
                ],
                line: orderLine(one.order),
                open: () => unawaited(
                  showGroup(context, session, open, GroupType.series, one.id),
                ),
              ),
          ]),
        ),
      if (shelf.alone.isNotEmpty)
        room(
          BookLane(
            session,
            shelf.series.isEmpty
                ? words.libraryBooks
                : words.libraryNotInSeries,
            shelf.alone,
            open,
            says: CoverWords.place,
          ),
        ),
    ];
  }
}
