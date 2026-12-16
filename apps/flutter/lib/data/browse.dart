import 'api.dart';
import 'catalog.dart';
import 'discovery.dart';

/// Kavita can serialize numeric provider identifiers as integers. Folder
/// libraries can use opaque text, including a significant leading zero.
String providerId(Object? value) {
  if (value is int && value >= 0) return value.toString();
  if (value is String && value.trim().isNotEmpty) return value;
  throw const ApiFailure(502, 'invalid_provider_id');
}

enum GroupType { author, series }

class CollectionRef {
  CollectionRef.fromJson(Json json, this.type)
    : id = providerId(json['id']),
      name = json['name'] as String,
      cover = json['cover'] as String?,
      count = json['books'] as int?,
      author = json['author'] as String?,
      series = json['series'] as int?,
      read = json['read'] as int? ?? 0;
  final GroupType type;
  final String name, id;
  final String? cover, author;
  final int? count, series;
  final int read;
}

class CollectionDetail {
  CollectionDetail.fromJson(Json data, this.type)
    : name = data['name'] as String,
      summary = data['summary'] as String?,
      author = data['author'] as String?,
      authorId = data['authorId'] == null ? null : providerId(data['authorId']),
      books = booksIn(data, 'books'),
      read = data['read'] as int? ?? 0,
      missing = (data['missing'] as List? ?? []).cast<int>(),
      nextId = data['next'] as String?;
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
  Matches.fromJson(Json data)
    : top = data['top'] == null
          ? null
          : CatalogBook.fromJson(data['top'] as Json),
      books = booksIn(data, 'books'),
      suggestion = data['suggestion'] as String?,
      people = items(data, 'people'),
      groups = [
        for (final author in items(data, 'authors'))
          CollectionRef.fromJson(author, GroupType.author),
        for (final series in items(data, 'series'))
          CollectionRef.fromJson(series, GroupType.series),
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
  Future<List<CollectionRef>> index(GroupType type) async {
    final series = type == GroupType.series;
    final data = await api.get(
      series ? Operation.readerSeries : Operation.readerAuthors,
    );
    return items(
      data,
      series ? 'series' : 'authors',
    ).map((entry) => CollectionRef.fromJson(entry, type)).toList();
  }

  Future<CollectionDetail> group(GroupType type, String id) async =>
      CollectionDetail.fromJson(
        await api.get(
          type == GroupType.series
              ? Operation.readerSeriesDetail
              : Operation.readerAuthorDetail,
          path: {'id': id},
        ),
        type,
      );
  Future<Matches> search(String query) async => Matches.fromJson(
    await api.get(Operation.readerSearch, query: {'query': query.trim()}),
  );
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
