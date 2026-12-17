import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'catalog.dart';

/// Kavita can serialize numeric provider identifiers as integers. Folder
/// libraries can use opaque text, including a significant leading zero.
String providerId(Object? value) {
  if (value is int && value >= 0) return value.toString();
  if (value is String && value.trim().isNotEmpty) return value;
  throw const ApiFailure(502, 'invalid_provider_id');
}

enum GroupType { author, series }

class CollectionRef {
  CollectionRef.series(wire.SeriesGroup group)
    : type = GroupType.series,
      id = providerId(group.id.value),
      name = group.name_,
      cover = group.cover,
      count = group.books,
      author = group.author,
      series = null,
      read = group.read ?? 0;
  CollectionRef.author(wire.Author author)
    : type = GroupType.author,
      id = providerId(author.id.value),
      name = author.name_,
      cover = author.cover,
      count = author.books,
      author = null,
      series = author.series,
      read = author.read ?? 0;
  final GroupType type;
  final String name, id;
  final String? cover, author;
  final int? count, series;
  final int read;
}

class CollectionDetail {
  CollectionDetail.series(wire.SeriesDetail data)
    : type = GroupType.series,
      name = data.name_,
      summary = data.summary,
      author = data.author,
      authorId = switch (data.authorId) {
        final id? => providerId(id.value),
        null => null,
      },
      books = data.books.map(CatalogBook.shelf).toList(),
      read = data.read ?? 0,
      missing = data.missing ?? const [],
      nextId = data.next;
  CollectionDetail.author(wire.AuthorDetail data)
    : type = GroupType.author,
      name = data.name_,
      summary = null,
      author = null,
      authorId = null,
      books = data.books.map(CatalogBook.shelf).toList(),
      read = data.read ?? 0,
      missing = const [],
      nextId = null;
  final GroupType type;
  final String name;
  final String? summary, author, authorId, nextId;
  final int read;
  final List<CatalogBook> books;
  final List<int> missing;
  CatalogBook? get next =>
      nextId == null ? null : books.where((b) => b.id == nextId).firstOrNull;
}

class Matches {
  Matches(wire.SearchResults data)
    : top = switch (data.top) {
        final book? => CatalogBook.shelf(book),
        null => null,
      },
      books = [...?data.books?.map(CatalogBook.shelf)],
      suggestion = data.suggestion,
      people = [...?data.people?.map((p) => p.toJson())],
      groups = [
        ...?data.authors?.map(CollectionRef.author),
        ...?data.series?.map(CollectionRef.series),
      ];
  final CatalogBook? top;
  final List<CatalogBook> books;
  final String? suggestion;
  final List<CollectionRef> groups;
  final List<Json> people;
}

class Browse {
  const Browse(this.api);
  final Api api;
  ApiCalls get _calls => ApiCalls(api);
  Future<List<CollectionRef>> index(GroupType type) async => switch (type) {
    GroupType.series => [
      for (final g in (await _calls.readerSeries()).series)
        CollectionRef.series(g),
    ],
    GroupType.author => [
      for (final a in (await _calls.readerAuthors()).authors)
        CollectionRef.author(a),
    ],
  };

  Future<CollectionDetail> group(GroupType type, String id) async =>
      switch (type) {
        GroupType.series => CollectionDetail.series(
          await _calls.readerSeriesDetail(id: id),
        ),
        GroupType.author => CollectionDetail.author(
          await _calls.readerAuthorDetail(id: id),
        ),
      };
  Future<Matches> search(String query) async =>
      Matches(await _calls.readerSearch(query: query.trim()));
  Future<Json> debrief(String id, int chapter) => api.get(
    Operation.getBooksIdDebrief,
    path: {'id': id},
    query: {'chapter': '$chapter'},
  );
  Future<Json> marks(String book) =>
      api.get(Operation.readerBookMarks, path: {'id': book});
  Future<Json> change(String book, String field, Object value) => api.get(
    Operation.readerMarkBook,
    path: {'id': book},
    body: {field: value},
  );
  Future<void> reset(String book) async {
    await api.call(Operation.readerStartOver, path: {'id': book});
  }
}
