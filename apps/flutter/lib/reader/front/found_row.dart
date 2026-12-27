import 'package:material_ui/material_ui.dart';

import '../../data/browse.dart';
import '../../data/catalog.dart';
import '../../data/films.dart';
import '../../domain/cover_title.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart' show PlainCover;
import '../i18n/language.dart';
import '../library_session.dart';
import '../watch/picture.dart';
import '../watch/words.dart';
import 'library_shelf.dart' show NamedShelf;
import 'parts.dart';
import 'portrait.dart';
import 'seated_cover.dart';

class FoundRow extends StatelessWidget {
  FoundRow.group(this.session, CollectionRef group, this.open, {super.key})
    : name = group.name,
      count = group.count,
      cover = group.covers.firstOrNull,
      author = group.type == GroupType.author ? group : null,
      film = null,
      _kind = group.type == GroupType.author
          ? ((words) => words.libraryKindAuthor)
          : ((words) => words.libraryKindSeries);

  FoundRow.shelf(this.session, NamedShelf shelf, this.open, {super.key})
    : name = shelf.name,
      count = shelf.count,
      cover = shelf.books.firstOrNull,
      author = null,
      film = null,
      _kind = ((words) => words.findKindCollection);

  FoundRow.film(this.session, VideoCard this.film, this.open, {super.key})
    : name = film.title,
      count = null,
      cover = null,
      author = null,
      _kind = ((words) => filmKind(words, film));

  final LibrarySession session;
  final String name;
  final int? count;
  final CoverRef? cover;
  final CollectionRef? author;
  final VideoCard? film;
  final VoidCallback open;
  final String Function(ReaderStrings words) _kind;

  static const seat = Size(46, 60);
  static const _tall = 78.0;

  @override
  Widget build(BuildContext context) {
    final line = [
      _kind(context.words),
      if (count case final count? when count > 0) bookCount(context, count),
    ].join(' · ');
    return Press(
      '$name, $line',
      open,
      Padding(
        padding: const EdgeInsets.symmetric(
          horizontal: UiEdge.page,
          vertical: 6,
        ),
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: _tall - 12),
          child: Row(
            spacing: 14,
            children: [
              SizedBox(
                width: seat.width,
                child: Center(child: _picture()),
              ),
              Expanded(
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 2,
                  children: [
                    text(
                      name,
                      PhoneText.body.size,
                      lines: largeText(context) ? 4 : 2,
                      tracking: -.35,
                    ),
                    text(line, PhoneText.second.size, color: quiet(context)),
                  ],
                ),
              ),
              WpGlyph(Icons.chevron_right, size: 16, color: quiet(context)),
            ],
          ),
        ),
      ),
      radius: UiCorner.cell,
      grow: false,
    );
  }

  Widget _picture() => switch (film) {
    final card? => _poster(card),
    null => _named(),
  };

  Widget _poster(VideoCard card) {
    final width = seat.height * 2 / 3;
    return ClipRRect(
      borderRadius: BorderRadius.circular(4),
      child: SizedBox(
        width: width,
        height: seat.height,
        child: FilmPicture(
          session.films,
          card.work,
          card.pictures,
          kinds: FilmPicture.posters,
          width: width,
          missing: PlainCover(coverTitle(card.title), width),
        ),
      ),
    );
  }

  Widget _named() => switch (author) {
    CollectionRef(:final id, portrait: final version?) =>
      ValueListenableBuilder(
        valueListenable: Portraits.of(session).watch(id, version, small: true),
        builder: (context, picture, _) =>
            picture.settled && picture.image == null
            ? _cover()
            : RoundPortrait(switch (picture.image) {
                final image? => ResizeImage(
                  image,
                  width: (seat.width * MediaQuery.devicePixelRatioOf(context))
                      .ceil(),
                  policy: ResizeImagePolicy.fit,
                ),
                null => null,
              }, seat.width),
      ),
    _ => _cover(),
  };

  Widget _cover() => switch (cover) {
    final book? => SeatedCover(
      session,
      book,
      seat.height,
      widest: seat.width,
      marked: false,
    ),
    null => SizedBox(
      width: seat.height * 2 / 3,
      height: seat.height,
      child: PlainCover(name, seat.height * 2 / 3),
    ),
  };
}
