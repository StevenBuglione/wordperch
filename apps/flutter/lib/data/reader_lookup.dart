import 'dart:async';
import 'package:uuid/uuid.dart';
import '../domain/book_search.dart';
import '../domain/text_anchor.dart';
import 'api.dart';
import 'edition.dart';
import 'progress.dart';

typedef BookHit = ({int chapter, int offset, TextHit text});

class ReaderLookup {
  ReaderLookup(this.editions, this.edition, this.progress, this.book);
  final Editions editions;
  final Edition edition;
  final Progress progress;
  final String book;
  Api get api => editions.api;
  Map<String, String> get path => {'id': book};

  Future<Json> index(String scope, String href, ReadRange? page) => api.get(
    Operation.readerXray,
    path: path,
    query: {
      'scope': scope,
      'href': href,
      if (page != null) ...{'from': '${page.start}', 'to': '${page.end}'},
    },
  );
  Future<Json> person(String name) =>
      api.get(Operation.readerXrayPerson, path: path, query: {'name': name});
  Future<Json> describe(
    String name,
    Json offer,
    Completer<void> cancel,
  ) async => (await api.call(
    Operation.readerRequestXrayDescription,
    path: path,
    cancellation: cancel,
    reader: progress.reader,
    body: {'name': name, 'offer': offer, 'operationId': const Uuid().v4()},
  )).object;
  Future<void> catchUp() async {
    await api.call(
      Operation.postBooksIdReadToPlace,
      path: path,
      reader: progress.reader,
    );
  }

  Future<SearchReach?> reach() async {
    try {
      final json = await progress.reach();
      return (
        href: json['href'] as String?,
        offset: json['offset'] as int? ?? 0,
        done: json['done'] == true,
      );
    } on ApiFailure catch (e) {
      if (e.unavailable) return null;
      rethrow;
    }
  }

  /// Limit excerpts before searching, including the text surrounding a match.
  /// The TV has section access only and cannot request the reader's manifest.
  Stream<BookHit> search(String query, int chapter, int offset) async* {
    final words = query.trim();
    if (words.length < 2) return;
    final read = await reach();
    final through = edition.chapters.indexOf(read?.href ?? '');
    int count = 0;
    for (int i = 0; i < edition.chapters.length; i++) {
      final href = edition.chapters[i];
      if (api.isDisplay) {
        if (read == null && i >= chapter ||
            read != null &&
                !read.done &&
                (i > through || i == through && read.offset <= 0)) {
          return;
        }
        final source = await editions.chapter(edition, href);
        final limit = searchableLength(
          chapter: i,
          start: 0,
          end: source.length,
          placeChapter: chapter,
          placeOffset: 0,
          reach: read,
          throughChapter: through,
        );
        for (final hit in findInBlock(source, words, limit)) {
          yield (chapter: i, offset: hit.start, text: hit);
          if (++count == 200) return;
        }
        continue;
      }
      for (final block in edition.blocks(href)) {
        final limit = searchableLength(
          chapter: i,
          start: block.start,
          end: block.end,
          placeChapter: chapter,
          placeOffset: offset,
          reach: read,
          throughChapter: through,
        );
        if (limit == 0) return;
        final source = await editions.block(edition.id, block);
        for (final hit in findInBlock(source, words, limit)) {
          yield (chapter: i, offset: block.start + hit.start, text: hit);
          if (++count == 200) return;
        }
      }
    }
  }
}
