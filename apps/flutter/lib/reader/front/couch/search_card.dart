import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../data/films.dart';
import '../../../domain/cover_title.dart';
import '../../../domain/study_entry.dart' show withoutGaps;
import '../../../kit.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/wp_glyph.dart';
import '../../artwork.dart' show PlainCover;
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../../watch/picture.dart';
import '../../watch/words.dart';
import '../library_shelf.dart' show NamedShelf;
import '../parts.dart' show bookCount;
import '../seated_cover.dart';
import 'linked_cover.dart';
import 'shelved.dart';

class FoundCard {
  const FoundCard(
    this.title,
    this.facts,
    this.open,
    this.picture, {
    this.book,
    this.session,
  });
  final LibrarySession? session;
  final String title;
  final String? facts;
  final VoidCallback open;
  final WidgetBuilder picture;
  final CatalogBook? book;

  static const _face = 120.0, _cover = 128.0;

  factory FoundCard.ofBook(
    BuildContext context,
    LibrarySession session,
    CatalogBook book,
    VoidCallback open,
  ) => FoundCard(
    book.title,
    [
      context.words.libraryKindBook,
      ?book.author,
      ?switch (book.firstPublished) {
        final year? when year > 0 => '$year',
        _ => null,
      },
    ].join(' · '),
    open,
    (_) => _jacket(session, CoverRef.of(book)),
    book: book,
    session: session,
  );

  factory FoundCard.ofGroup(
    BuildContext context,
    LibrarySession session,
    CollectionRef one,
    VoidCallback open,
  ) {
    final author = one.type == GroupType.author;
    final count = one.count ?? one.covers.length;
    return FoundCard(
      one.name,
      [
        author
            ? context.words.libraryKindAuthor
            : context.words.libraryKindSeries,
        if (count > 0) bookCount(context, count),
      ].join(' · '),
      open,
      (_) => author && (one.portrait != null || one.covers.isEmpty)
          ? AuthorFace(session, one, _face)
          : one.covers.isEmpty
          ? NameCover(one.name, _cover)
          : _jacket(session, one.covers.first),
    );
  }

  factory FoundCard.ofShelf(
    BuildContext context,
    LibrarySession session,
    NamedShelf one,
    VoidCallback open,
  ) => FoundCard(
    one.name,
    [
      context.words.findKindCollection,
      if (one.count case final count?) bookCount(context, count),
    ].join(' · '),
    open,
    (_) => one.books.isEmpty
        ? NameCover(one.name, _cover)
        : _jacket(session, one.books.first),
  );

  factory FoundCard.ofFilm(
    BuildContext context,
    Films films,
    VideoCard one,
    VoidCallback open,
  ) {
    const wide = _cover * 2 / 3;
    return FoundCard(
      one.title,
      filmKind(context.words, one),
      open,
      (_) => ClipRRect(
        borderRadius: BorderRadius.circular(7),
        child: SizedBox(
          width: wide,
          height: _cover,
          child: FilmPicture(
            films,
            one.work,
            one.pictures,
            kinds: FilmPicture.posters,
            width: wide,
            missing: PlainCover(coverTitle(one.title), wide),
          ),
        ),
      ),
    );
  }

  factory FoundCard.ofPerson(
    BuildContext context,
    Json one,
    VoidCallback open,
  ) {
    final words = context.words;
    final (book, chapter) = (one['bookTitle'], one['firstChapter']);
    return FoundCard(
      one['name'] as String,
      switch (one['mentions'] ?? 1) {
        1 => words.librarySearchPersonOnce(book, chapter),
        final many => words.librarySearchPersonTimes(book, chapter, many),
      },
      open,
      (_) => _Sign(
        one['kind'] == 'place' ? Icons.place_outlined : Icons.person_outline,
      ),
    );
  }

  factory FoundCard.ofNote(Json note, VoidCallback open) => FoundCard(
    withoutGaps(
      note['quote'] as String? ?? note['body'] as String? ?? '',
    ).trim(),
    note['bookTitle'] as String?,
    open,
    (_) => const _Sign(Icons.edit_note_rounded),
  );

  factory FoundCard.ofQuestion(String question, VoidCallback open) => FoundCard(
    question,
    null,
    open,
    (_) => const _Sign(Icons.auto_awesome_outlined),
  );

  static Widget _jacket(LibrarySession session, CoverRef book) => ClipRRect(
    borderRadius: BorderRadius.circular(7),
    child: SeatedCover(session, book, _cover, widest: _face),
  );
}

class _Sign extends StatelessWidget {
  const _Sign(this.icon);
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Container(
      width: 96,
      height: 96,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: ink.withValues(alpha: .1),
        shape: BoxShape.circle,
      ),
      child: WpGlyph(icon, size: 46, color: ink),
    );
  }
}

class FoundFace extends StatelessWidget {
  const FoundFace(this.card, {super.key});
  final FoundCard card;

  static const tall = 166.0;

  static double extent(BuildContext context) =>
      tall + (MediaQuery.textScalerOf(context).scale(30) - 30) * 2;

  @override
  Widget build(BuildContext context) {
    final up = Standing.of(context);
    return Lifted(
      radius: 22,
      by: 1.05,
      tilt: .4,
      shine: false,
      child: Standing(
        false,
        child: AnimatedContainer(
          duration: motion(context, CouchLook.change.inMilliseconds),
          padding: const EdgeInsets.symmetric(horizontal: 20),
          decoration: BoxDecoration(
            color: up
                ? Tones.focused.canvas
                : Tones.of(context).ink.withValues(alpha: .12),
            borderRadius: BorderRadius.circular(22),
          ),
          child: LitInk(
            up,
            child: Builder(builder: (context) => _inside(context, up: up)),
          ),
        ),
      ),
    );
  }

  Widget _picture(BuildContext context, {required bool up}) =>
      switch ((card.session, card.book)) {
        (final session?, final book?) => LinkedCover(
          session,
          CoverRef.of(book),
          corner: 7,
          up: up,
          child: card.picture(context),
        ),
        _ => card.picture(context),
      };

  Widget _inside(BuildContext context, {required bool up}) => Row(
    spacing: 24,
    children: [
      SizedBox(
        width: 120,
        child: Center(child: _picture(context, up: up)),
      ),
      Expanded(
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(
              card.title,
              30,
              weight: FontWeight.w600,
              tracking: -.3,
              height: 1.2,
              lines: 2,
              color: Tones.of(context).ink,
            ),
            if (card.facts case final line?)
              text(
                line,
                24,
                color: Tones.of(context).ink.withValues(alpha: .62),
                lines: 1,
              ),
          ],
        ),
      ),
    ],
  );
}
