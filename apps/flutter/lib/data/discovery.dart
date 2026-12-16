import 'api.dart';
import 'catalog.dart';

List<Json> items(Json data, String field) =>
    (data[field] as List? ?? const []).cast<Json>();
List<CatalogBook> booksIn(Json data, String field) =>
    items(data, field).map(CatalogBook.fromJson).toList();
typedef BookRow = ({String title, List<CatalogBook> books, String? reason});

class Discovery {
  Discovery.fromJson(Json result)
    : canRead = result['canRead'] == true,
      offline = result['libraryOffline'] == true,
      noLibrary = result['noLibrary'] == true,
      passage = (result['passage'] as Json?)?['text'] as String? {
    final reading = booksIn(result, 'reading');
    // The server removes the hero from the reading row. On a fresh account
    // featured can also be an unread recommendation without a checkpoint.
    final hero = result['featured'] as Json?;
    featured =
        hero?['sectionHref'] is String &&
            (hero?['progressPercent'] as int? ?? 0) < 100
        ? CatalogBook.fromJson(hero!)
        : reading.firstOrNull;
    final shelves = items(result, 'shelves');
    void add(String title, List<CatalogBook> books, [String? why]) {
      if (books.isNotEmpty) rows.add((title: title, books: books, reason: why));
    }

    void curated(bool lead) {
      for (final shelf in shelves.where((s) => (s['lead'] == true) == lead)) {
        add(
          shelf['title'] as String,
          booksIn(shelf, 'books'),
          shelf['why'] as String?,
        );
      }
    }

    add('Continue reading', [
      ?featured,
      ...reading.where((book) => book.id != featured?.id),
    ]);
    curated(true);
    add('Next in your series', booksIn(result, 'upNext'));
    add('Recently added', booksIn(result, 'books'));
    curated(false);
  }
  final bool canRead, offline, noLibrary;
  final String? passage;
  late final CatalogBook? featured;
  final rows = <BookRow>[];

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
