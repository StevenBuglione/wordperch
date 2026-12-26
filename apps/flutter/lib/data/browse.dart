import 'dart:typed_data';

import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'catalog.dart';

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
      letter = group.letter,
      sortName = null,
      status = group.status?.wire ?? 'unread',
      covers = _covers(group.covers, group.cover, group.name_),
      missing = group.missing ?? const [],
      portrait = null,
      read = group.read ?? 0;
  CollectionRef.author(wire.Author author)
    : type = GroupType.author,
      id = providerId(author.id.value),
      name = author.name_,
      cover = author.cover,
      count = author.books,
      author = null,
      series = author.series,
      letter = author.letter,
      sortName = author.sortName,
      status = author.status ?? 'unread',
      covers = _covers(author.covers, author.cover, author.name_),
      missing = const [],
      portrait = author.portrait,
      read = author.read ?? 0;

  static List<CoverRef> _covers(
    List<wire.CoverBook>? covers,
    String? cover,
    String name,
  ) => [
    if (covers != null)
      ...covers.map(CoverRef.wire)
    else if (cover != null)
      CoverRef(id: cover, title: name, named: false),
  ];
  final GroupType type;
  final String name, id, status;
  final String? letter, sortName, portrait;
  final List<CoverRef> covers;
  final List<int> missing;
  final String? cover, author;
  final int? count, series;
  final int read;
}

class CollectionDetail {
  CollectionDetail.series(wire.SeriesDetail data)
    : type = GroupType.series,
      id = providerId(data.id.value),
      name = data.name_,
      sortName = null,
      summary = data.summary,
      ownSummary = data.summaryOf == wire.SeriesDetailSummaryOf.series,
      summaryBook = data.summaryBook,
      nextSummary = data.nextSummary,
      genres = data.genres ?? const [],
      publishedFrom = data.publishedFrom,
      publishedTo = data.publishedTo,
      biography = null,
      portrait = null,
      years = null,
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
      id = providerId(data.id.value),
      name = data.name_,
      sortName = data.sortName,
      summary = null,
      ownSummary = false,
      summaryBook = null,
      nextSummary = null,
      genres = const [],
      publishedFrom = null,
      publishedTo = null,
      biography = data.biography,
      portrait = data.portrait,
      years = data.years,
      author = null,
      authorId = null,
      books = data.books.map(CatalogBook.shelf).toList(),
      read = data.read ?? 0,
      missing = const [],
      nextId = null;
  final GroupType type;
  final String id, name;
  final String? sortName, summaryBook, nextSummary;
  final String? summary, author, authorId, nextId;
  final bool ownSummary;
  final List<String> genres;
  final int? publishedFrom, publishedTo;
  final wire.AuthorBiography? biography;
  final wire.AuthorPortrait? portrait;
  final wire.AuthorYears? years;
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
  Future<List<CollectionRef>> index(GroupType type, {int? covers}) async =>
      switch (type) {
        GroupType.series => [
          for (final g in (await _calls.readerSeries(covers: covers)).series)
            CollectionRef.series(g),
        ],
        GroupType.author => [
          for (final a in (await _calls.readerAuthors(covers: covers)).authors)
            CollectionRef.author(a),
        ],
      };

  Future<CollectionDetail> group(
    GroupType type,
    String id, {
    String? language,
  }) async => switch (type) {
    GroupType.series => CollectionDetail.series(
      await _calls.readerSeriesDetail(id: id),
    ),
    GroupType.author => CollectionDetail.author(
      await _calls.readerAuthorDetail(id: id, language: language),
    ),
  };
  Future<Uint8List?> portrait(
    String author,
    String version, {
    bool small = false,
  }) async {
    final reply = await api.call(
      Operation.readerAuthorPortrait,
      path: {'id': author},
      query: {'size': small ? 'small' : 'large', 'v': version},
      allow: {404},
    );
    return reply.status == 404 || reply.bytes.isEmpty ? null : reply.bytes;
  }

  Future<Matches> search(String query, {int? covers}) async =>
      Matches(await _calls.readerSearch(query: query.trim(), covers: covers));
  Future<Json> debrief(
    String id,
    int chapter, [
    (String, int)? within,
  ]) => api.get(
    Operation.getBooksIdDebrief,
    path: {'id': id},
    query: {
      'chapter': '$chapter',
      if (within case (final href, final at)) ...{'href': href, 'at': '$at'},
    },
  );
  Future<Json> marks(String book) =>
      api.get(Operation.readerBookMarks, path: {'id': book});
  Future<Json> change(String book, String field, Object value) => api.get(
    Operation.readerMarkBook,
    path: {'id': book},
    body: {field: value},
  );
  Future<void> useOriginalCover(String book, bool original) =>
      ApiCalls(api).readerChooseCover(
        id: book,
        body: wire.CoverChoice(original: original),
      );
  Future<void> reset(String book) async {
    await api.call(Operation.readerStartOver, path: {'id': book});
  }
}
