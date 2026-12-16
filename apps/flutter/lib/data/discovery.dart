import 'api.dart';
import 'catalog.dart';

List<Json> items(Json data, String field) =>
    (data[field] as List? ?? const []).cast<Json>();
List<CatalogBook> booksIn(Json data, String field) =>
    items(data, field).map(CatalogBook.fromJson).toList();
typedef BookRow = ({
  String? builtIn,
  String title,
  List<CatalogBook> books,
  String? reason,
});

class Discovery {
  Discovery.fromJson(Json result)
    : canRead = result['canRead'] == true,
      offline = result['libraryOffline'] == true,
      noLibrary = result['noLibrary'] == true,
      notes = items(result, 'notes'),
      catchUp = items(result, 'catchUp'),
      passageChapter = (result['passage'] as Json?)?['chapter'] as int?,
      passage = (result['passage'] as Json?)?['text'] as String? {
    reading = booksIn(result, 'reading');
    titles = booksIn(result, 'books');
    // An unread recommendation has no checkpoint. Only a book in progress
    // can become the implicit Ask context.
    final hero = result['featured'] as Json?;
    featured = hero == null ? null : CatalogBook.fromJson(hero);
    final percent = featured?.percent ?? 0;
    askBook = percent > 0 && percent < 100 ? featured : reading.firstOrNull;
    final shelves = items(result, 'shelves');
    void add(
      String id,
      String title,
      List<CatalogBook> books, [
      String? reason,
      bool generated = false,
    ]) {
      if (books.isNotEmpty) {
        (groups[id] ??= []).add((
          builtIn: generated ? null : id,
          title: title,
          books: books,
          reason: reason,
        ));
      }
    }

    upNext = booksIn(result, 'upNext');
    add(
      'also',
      'Also reading',
      reading.where((b) => b.id != featured?.id).toList(),
    );
    add('upnext', 'Up next', upNext);
    final seen = {
      featured?.id,
      ...reading.map((b) => b.id),
      ...upNext.map((b) => b.id),
    };
    add(
      'recent',
      'Recently added',
      titles.where((b) => !seen.contains(b.id)).toList(),
    );
    for (final shelf in shelves) {
      add(
        shelf['lead'] == true ? 'lead' : shelf['id'] as String,
        shelf['title'] as String,
        booksIn(shelf, 'books'),
        shelf['why'] as String?,
        true,
      );
    }
  }
  final bool canRead, offline, noLibrary;
  final List<Json> notes, catchUp;
  final String? passage;
  final int? passageChapter;
  late final List<CatalogBook> upNext, titles, reading;
  late final CatalogBook? featured, askBook;
  final groups = <String, List<BookRow>>{};

  static Future<Discovery> load(Api api) async => Discovery.fromJson(
    await api.get(
      Operation.readerHome,
      query: {'utcOffset': DateTime.now().timeZoneOffset.inMinutes.toString()},
    ),
  );
}

class Details {
  Details.fromJson(Json data)
    : book = CatalogBook.fromJson(data['book'] as Json),
      canRead = data['canRead'] == true,
      sections = items(data, 'sections'),
      notes = items(data, 'notes'),
      enrichments = items(data, 'enrichments'),
      about = data['about'] as Json? ?? {},
      series = data['series'] as Json? ?? {};
  final CatalogBook book;
  final bool canRead;
  final List<Json> sections, notes, enrichments;
  final Json about, series;
}
