import 'admin_door.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart';

export 'api/models.g.dart'
    show
        BookFilm,
        ScreenFilm,
        ScreenFilmNamed,
        ScreenFilms,
        ScreenIdentifier,
        ScreenIdentifierKind,
        ScreenKind,
        ScreenLink,
        ScreenLinkAbout,
        ScreenLinks;

typedef FilmChoice = ({
  ScreenLinkAbout about,
  ScreenFilm? film,
  ScreenFilmNamed? named,
});

class BookFilms {
  BookFilms(this.api, this.book)
    : _calls = ApiCalls(api),
      door = AdminDoor(api);
  final Api api;
  final String book;
  final AdminDoor door;
  final ApiCalls _calls;

  Future<List<BookFilm>> shown() async =>
      (await _calls.getBookScreen(book: book)).films;

  Future<ScreenLinks> links() => _calls.adminScreenLinks(book: book);

  Future<ScreenFilms> search(String words) => _calls.adminScreenFilms(
    words: words.trim().isEmpty ? null : words.trim(),
  );

  Future<bool> offered() async =>
      (await _calls.getAdminVideo()).sources.isNotEmpty;

  Future<ScreenLinks> add(FilmChoice choice) => _calls.adminScreenLinkAdd(
    body: ScreenLinkNew(
      book: book,
      about: choice.about,
      film: _said(choice, ScreenRelation.adaptation),
    ),
  );

  Future<ScreenLinks> change(ScreenLink link, FilmChoice choice) async {
    if (choice.about == link.about) {
      return _calls.adminScreenLinkChange(
        link: link.id,
        book: book,
        body: _said(choice, link.relation),
      );
    }
    await add(choice);
    return remove(link);
  }

  Future<ScreenLinks> remove(ScreenLink link) =>
      _calls.adminScreenLinkRemove(link: link.id, book: book);

  static ScreenLinkChange _said(FilmChoice choice, ScreenRelation relation) =>
      ScreenLinkChange(
        relation: relation,
        film: choice.film?.id,
        named: choice.film == null ? choice.named : null,
      );
}
