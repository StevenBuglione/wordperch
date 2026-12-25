import 'package:material_ui/material_ui.dart';

import '../../../data/api/models.g.dart' show AuthorSource, AuthorSourceKind;
import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../domain/portrait_place.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../shelves.dart';
import '../author_hero.dart';
import '../author_shelf.dart';
import '../parts.dart';
import '../portrait.dart';
import '../seated_cover.dart';
import 'covers.dart';
import 'group_head.dart';
import 'group_page.dart';
import 'look.dart';
import 'poster.dart';
import 'series.dart';

class CouchAuthor extends StatelessWidget {
  const CouchAuthor(this.session, this.author, this.open, {super.key});
  final LibrarySession session;
  final CollectionDetail author;
  final BookAction open;

  @override
  Widget build(BuildContext context) =>
      AuthorPortraitWatch(session, author, (context, portrait) {
        final shelf = AuthorShelf(author, readingOrder: session.readingOrder);
        final count = shelf.books.length;
        return GroupPage([
          SliverToBoxAdapter(
            child: GroupHead(
              author.name,
              picture: _face(portrait, shelf.books.firstOrNull),
              facts: context.words.libraryBooksInYourLibrary(
                count,
                grouped(context, count),
              ),
              about: author.biography?.text,
              notes: [
                if (author.biography case final told?)
                  ?_credit(context.words.libraryBiography, told.source),
                if (author.portrait case final picture?
                    when portrait.place != PortraitPlace.none)
                  ?_credit(context.words.libraryPicture, picture.source),
              ],
            ),
          ),
          SliverList.list(children: _lanes(context, shelf)),
        ]);
      });

  static String? _credit(String what, AuthorSource source) =>
      source.kind == AuthorSourceKind.admin
      ? null
      : [what, ?source.creator, ?source.licence, source.name_].join(' \u00b7 ');

  Widget? _face(SeenPortrait portrait, CatalogBook? known) {
    final face = portrait.place == PortraitPlace.none
        ? switch (known) {
            final book? => _KnownFor(session, CoverRef.of(book)),
            null => null,
          }
        : RoundPortrait(portrait.image, GroupHead.face);
    return face == null
        ? null
        : ExcludeSemantics(
            child: DecoratedBox(
              decoration: const BoxDecoration(
                shape: BoxShape.circle,
                boxShadow: [
                  BoxShadow(
                    color: Color(0x59000000),
                    blurRadius: 40,
                    offset: Offset(0, 16),
                  ),
                ],
              ),
              child: face,
            ),
          );
  }

  List<Widget> _lanes(BuildContext context, AuthorShelf shelf) {
    final words = context.words;
    return [
      for (final (i, one) in shelf.series.indexed)
        VolumeLane(
          session,
          seriesRow(words, one.name),
          one.order.volumes,
          open,
          next: one.order.next,
          first: i == 0,
        ),
      if (shelf.alone.isNotEmpty)
        Padding(
          padding: const EdgeInsets.only(bottom: CouchSize.between),
          child: BookLane(
            session,
            shelf.series.isEmpty ? words.libraryBooks : words.couchMoreBooks,
            shelf.alone,
            open,
            says: CoverWords.place,
            first: shelf.series.isEmpty,
          ),
        ),
    ];
  }
}

final _whole = RegExp(
  r'^the\s|\b(series|saga|trilogy|cycle|chronicles|serie|saga|trilogía|ciclo|crónicas)\b',
  caseSensitive: false,
);

String seriesRow(ReaderStrings words, String name) =>
    _whole.hasMatch(name) ? name : words.couchSeriesRow(name);

class _KnownFor extends StatelessWidget {
  const _KnownFor(this.session, this.book);
  final LibrarySession session;
  final CoverRef book;

  @override
  Widget build(BuildContext context) => ClipOval(
    child: SizedBox.square(
      dimension: GroupHead.face,
      child: Stack(
        alignment: Alignment.center,
        children: [
          Positioned.fill(child: SoftCover(session, book)),
          SeatedCover(session, book, GroupHead.face * .7),
        ],
      ),
    ),
  );
}
