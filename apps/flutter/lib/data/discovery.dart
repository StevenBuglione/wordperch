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
      passage = (result['passage'] as Json?)?['text'] as String? {
    final reading = booksIn(result, 'reading');
    // The server removes the hero from the reading row. On a fresh account
    // featured can also be an unread recommendation without a checkpoint.
    final hero = result['featured'] as Json?;
    askBook = (hero?['progressPercent'] as int? ?? 0) > 0
        ? CatalogBook.fromJson(hero!)
        : reading.firstOrNull;
    featured =
        hero?['sectionHref'] is String &&
            (hero?['progressPercent'] as int? ?? 0) < 100
        ? CatalogBook.fromJson(hero!)
        : reading.firstOrNull;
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
      booksIn(result, 'books').where((b) => !seen.contains(b.id)).toList(),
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
  late final List<CatalogBook> upNext;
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
