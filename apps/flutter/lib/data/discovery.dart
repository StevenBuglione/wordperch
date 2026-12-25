import '../domain/returning.dart';
import '../domain/wire_values.dart' show items;
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'arrival.dart';
import 'catalog.dart';
import 'catch_ups.dart';

export '../domain/wire_values.dart' show items;

List<CatalogBook> booksIn(Json data, String field) =>
    items(data, field).map(CatalogBook.fromJson).toList();
typedef BookRow = ({
  String? builtIn,
  String title,
  List<CatalogBook> books,
  String? reason,
});

class Discovery {
  Discovery(wire.Home result)
    : canRead = result.canRead,
      offline = result.libraryOffline ?? false,
      readerName = result.readerName,
      deviceName = result.deviceName,
      noLibrary = result.noLibrary ?? false,
      arriving = Arrival.of(result.arriving, result.arrivingFrom),
      notes = [for (final n in result.notes) n.toJson()],
      catchUp = [
        for (final c in result.catchUp ?? const <wire.CatchUp>[]) c.toJson(),
      ],
      highlight = result.highlight,
      passageChapter = result.passage?.chapter,
      passage = result.passage?.text {
    List<CatalogBook> books(List<wire.HomeBook>? rows) => [
      ...?rows?.map(CatalogBook.home),
    ];
    reading = books(result.reading);
    titles = books(result.books);
    final hero = result.featured;
    featured = hero == null ? null : CatalogBook.home(hero);
    returning = homeReturn(hero?.returning);
    final percent = featured?.percent ?? 0;
    askBook = percent > 0 && percent < 100 ? featured : reading.firstOrNull;
    final shelves = result.shelves ?? const <wire.HomeShelf>[];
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

    upNext = books(result.upNext);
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
        shelf.lead == true ? 'lead' : shelf.id.wire,
        shelf.title,
        books(shelf.books),
        shelf.why,
        true,
      );
    }
  }
  bool get hasBooks => featured != null || groups.isNotEmpty;
  final String readerName;
  final String? deviceName;
  final bool canRead, offline, noLibrary;
  final Arrival? arriving;
  final List<Json> notes, catchUp;
  final wire.HomeHighlight? highlight;
  final String? passage;
  final int? passageChapter;
  late final List<CatalogBook> upNext, titles, reading;
  late final CatalogBook? featured, askBook;
  late final HomeReturn? returning;
  final groups = <String, List<BookRow>>{};

  static Future<Discovery> load(Api api) async => Discovery(
    await ApiCalls(
      api,
    ).readerHome(utcOffset: DateTime.now().timeZoneOffset.inMinutes),
  );
}

class Details {
  Details.fromJson(Json data)
    : book = CatalogBook.fromJson(data['book'] as Json),
      canRead = data['canRead'] == true,
      shared = data['shared'] == true,
      sections = items(data, 'sections'),
      notes = items(data, 'notes'),
      contents = items(data, 'contents'),
      enrichments = items(data, 'enrichments'),
      about = data['about'] as Json? ?? {},
      series = data['series'] as Json? ?? {};
  final CatalogBook book;
  final bool canRead, shared;
  final List<Json> sections, notes, contents, enrichments;
  final Json about, series;
}
