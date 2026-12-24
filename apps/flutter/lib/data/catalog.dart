import 'dart:typed_data';

import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'lending.dart';

class ReaderIdentity {
  ReaderIdentity.fromJson(Json data)
    : id = data['id'] as String,
      name = data['name'] as String,
      role = data['role'] as String,
      libraryAvailable = data['libraryAvailable'] != false,
      wordPerchAccount = data['wordPerchAccount'] == true,
      username = data['username'] as String?,
      permissions = Map.unmodifiable(
        data['permissions'] as Json? ?? const <String, dynamic>{},
      );
  final String id, name, role;
  final String? username;
  final bool libraryAvailable, wordPerchAccount;
  final Json permissions;
  bool get canAsk => permissions['intelligence'] != false;
}

class Accounts {
  const Accounts(this.api);
  final Api api;
  Future<String> status() async =>
      (await ApiCalls(api).setupStatus()).state.wire;
  Future<ReaderIdentity> me() async =>
      ReaderIdentity.fromJson(await api.get(Operation.currentOwner));
  Future<ReaderIdentity> signIn({
    String key = '',
    String? username,
    String? password,
    String? invitation,
  }) async => ReaderIdentity.fromJson(
    await api.get(
      Operation.signInKavita,
      body: wire.SignInRequest(
        key: key.trim(),
        username: username?.trim(),
        password: password,
        invitation: invitation,
      ).toJson(),
    ),
  );
  Future<void> signOut() => api.signOut();
}

class CatalogBook {
  CatalogBook.fromJson(Json book)
    : id = book['id'] as String,
      title = book['title'] as String,
      loan = switch (book['loan']) {
        final Json v => BorrowedCopy.fromJson(v),
        _ => null,
      },
      chapter = book['chapter'] as int?,
      chapters = book['chapters'] as int?,
      minutes = book['minutes'] as int?,
      minutesLeft = book['minutesLeft'] as int?,
      words = book['words'] as int?,
      wordsLeft = book['wordsLeft'] as int?,
      library = book['library'] as String,
      author = book['author'] as String?,
      series = book['series'] as String?,
      seriesId = book['seriesId']?.toString(),
      number = book['number'] as num?,
      year = book['year'] as int?,
      status = book['status'] as String? ?? 'unread',
      percent = book['progressPercent'] as int? ?? 0;

  CatalogBook.shelf(wire.ShelfBook book)
    : id = book.id,
      title = book.title,
      loan = null,
      chapter = null,
      chapters = null,
      minutes = null,
      minutesLeft = null,
      words = null,
      wordsLeft = null,
      library = book.library,
      author = book.author,
      series = book.series,
      seriesId = book.seriesId?.value.toString(),
      number = book.number,
      year = book.year,
      status = book.status?.wire ?? 'unread',
      percent = book.progressPercent ?? 0;

  CatalogBook.home(wire.HomeBook book)
    : id = book.id,
      title = book.title,
      loan = book.loan,
      chapter = book.chapter,
      chapters = book.chapters,
      minutes = book.minutes,
      minutesLeft = book.minutesLeft,
      words = book.words,
      wordsLeft = book.wordsLeft,
      library = book.library,
      author = book.author,
      series = null,
      seriesId = null,
      number = null,
      year = null,
      status = 'unread',
      percent = book.progressPercent;
  final BorrowedCopy? loan;
  final String id, title, library, status;
  final String? author, series, seriesId;
  final num? number;
  String? get volumeNumber =>
      number?.toString().replaceFirst(RegExp(r'\.0$'), '');
  final int? year, chapter, chapters, minutes, minutesLeft, words, wordsLeft;
  final int percent;
}

class ShelfPage {
  ShelfPage(wire.Shelf data)
    : books = data.books.map(CatalogBook.shelf).toList(),
      cursor = data.nextCursor,
      total = data.total,
      counts = switch (data.counts) {
        final c? => {
          'all': c.all,
          'reading': c.reading,
          'unread': c.unread,
          'finished': c.finished,
        },
        null => const {},
      },
      syncing = data.syncing?.toJson(),
      arriving = data.arriving,
      libraries = data.libraries;
  final List<CatalogBook> books;
  final String? cursor;
  final int? total;
  final Map<String, int> counts;
  final Json? syncing;
  final wire.Arriving? arriving;
  final List<String> libraries;
}

class Catalog {
  const Catalog(this.api);
  final Api api;
  Future<ShelfPage> page({
    String? cursor,
    String? series,
    String? author,
    String? shelf,
    String query = '',
    String status = 'all',
    String sort = 'added',
    int? wpm,
  }) async => ShelfPage(
    await ApiCalls(api).readerShelf(
      cursor: cursor,
      series: series,
      author: author,
      shelf: shelf,
      wpm: wpm,
      query: query.trim().isEmpty ? null : query.trim(),
      status: status == 'all' ? null : status,
      sort: sort == 'added' ? null : sort,
    ),
  );
  Future<CatalogBook> book(String id) async {
    if (api.isDisplay) {
      final value = CatalogBook.fromJson((await details(id))['book'] as Json);
      if (value.id != id) throw const ApiFailure(409, 'book_changed');
      return value;
    }
    return CatalogBook.shelf(await ApiCalls(api).bookDetail(id: id));
  }

  Future<Json> details(String id) =>
      api.get(Operation.readerBookDetail, path: {'id': id});
  Future<Uint8List?> cover(String id) async {
    final result = await api.call(
      Operation.bookCover,
      path: {'id': id},
      allow: {404},
    );
    return result.status == 404 ? null : result.bytes;
  }
}
