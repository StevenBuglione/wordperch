import 'api.dart';
import 'api/models.g.dart'
    show ShelfBooksChange, ShelfOrder, ShelfPreview, UpNextOrder;
import 'browse.dart';
import 'catalog.dart';
import 'decode.dart';
import 'discovery.dart';

/// WordPerch collections and Kavita reading lists have separate APIs and
/// identifier formats. A shared display can browse both and order Up next.
class ShelfRepository {
  const ShelfRepository(this.api);
  final Api api;
  Future<Json> shelves({String? book}) =>
      api.get(Operation.readerShelves, query: {'book': ?book});
  Future<Json> info(String id) =>
      api.get(Operation.readerShelfInfo, path: {'id': id});
  Future<Json> save(Json draft, {String? id}) => api.get(
    id == null ? Operation.createReaderShelf : Operation.updateReaderShelf,
    path: {'id': ?id},
    body: draft,
  );
  Future<void> remove(String id) async {
    await api.call(Operation.removeReaderShelf, path: {'id': id});
  }

  Future<int> preview(Json rules, int wpm) async => (await api.call(
    Operation.previewReaderShelf,
    query: {'wpm': '$wpm'},
    body: rules,
  )).decode(ShelfPreview.fromJson).books;
  Future<Json> change(String id, String book, {bool remove = false}) => api.get(
    Operation.changeReaderShelfBooks,
    path: {'id': id},
    body:
        (remove
                ? ShelfBooksChange(remove: [book])
                : ShelfBooksChange(add: [book]))
            .toJson(),
  );
  Future<void> order(
    List<String> ids, {
    String? shelf,
    bool upNext = false,
  }) async {
    final op = upNext
        ? Operation.readerReorderUpNext
        : shelf == null
        ? Operation.orderReaderShelves
        : Operation.orderReaderShelfBooks;
    await api.call(
      op,
      path: {'id': ?shelf},
      body: upNext
          ? UpNextOrder(books: ids).toJson()
          : ShelfOrder(ids: ids).toJson(),
    );
  }

  Future<List<Json>> lists({String? book}) async => items(
    await api.get(Operation.readerReadingLists, query: {'book': ?book}),
    'lists',
  );
  Future<Json> list(String id) =>
      api.get(Operation.readerReadingList, path: {'list': id});
  Future<List<Json>> updateList(
    String book, {
    String? title,
    Json? list,
  }) async {
    final id = list == null ? null : providerId(list['id']);
    final removing = list?['has'] == true;
    final raw = await api.get(
      removing ? Operation.readerRemoveFromList : Operation.readerAddToList,
      path: {'id': book, if (removing) 'list': id!},
      body: removing
          ? null
          : {
              'title': ?title?.trim(),
              if (id != null)
                'listId': RegExp(r'^(0|[1-9][0-9]{0,8})$').hasMatch(id)
                    ? int.parse(id)
                    : id,
            },
    );
    return items(raw, 'lists');
  }

  Future<Map<String, BookRow>> homeRows(int wpm) async {
    final result = <String, BookRow>{};
    final data = await shelves();
    for (final row in items(
      data,
      'mine',
    ).where((s) => s['home'] == true).take(8)) {
      final id = row['id'] as String;
      try {
        final page = await Catalog(
          api,
        ).page(shelf: id, sort: 'shelf', wpm: wpm);
        if (page.books.isNotEmpty) {
          result[id] = (
            builtIn: null,
            title: row['name'] as String,
            books: page.books.take(20).toList(),
            reason: null,
          );
        }
      } on ApiFailure {
        /* An unavailable shelf cannot block Home. */
      }
    }
    return result;
  }

  Future<List<CatalogBook>> allBooks(String id, int wpm) async {
    final books = <CatalogBook>[];
    String? cursor;
    do {
      final next = await Catalog(
        api,
      ).page(shelf: id, sort: 'shelf', cursor: cursor, wpm: wpm);
      books.addAll(next.books);
      if (next.cursor == cursor || next.books.isEmpty) break;
      cursor = next.cursor;
    } while (cursor != null);
    return books;
  }
}
