import 'lending.dart';
import 'dart:typed_data';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show SignInRequest;

class ReaderIdentity {
  ReaderIdentity.fromJson(Json data)
    : id = data['id'] as String,
      name = data['name'] as String,
      role = data['role'] as String,
      permissions = Map.unmodifiable(
        data['permissions'] as Json? ?? const <String, dynamic>{},
      );
  final String id, name, role;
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
      body: SignInRequest(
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
  final BorrowedCopy? loan;
  final String id, title, library, status;
  final String? author, series, seriesId;
  final num? number;
  final int? year, chapter, chapters, minutes, minutesLeft, words, wordsLeft;
  final int percent;
}

class ShelfPage {
  ShelfPage.fromJson(Json data)
    : books = [
        for (final b in (data['books'] as List).cast<Json>())
          CatalogBook.fromJson(b),
      ],
      cursor = data['nextCursor'] as String?,
      total = data['total'] as int?,
      counts = (data['counts'] as Json? ?? const {}).cast<String, int>(),
      syncing = data['syncing'] as Json?,
      libraries = (data['libraries'] as List).cast<String>();
  final List<CatalogBook> books;
  final String? cursor;
  final int? total;
  final Map<String, int> counts;
  final Json? syncing;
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
  }) async => ShelfPage.fromJson(
    await api.get(
      Operation.readerShelf,
      query: {
        'cursor': ?cursor,
        'series': ?series,
        'author': ?author,
        'shelf': ?shelf,
        'wpm': ?wpm?.toString(),
        if (query.trim().isNotEmpty) 'query': query.trim(),
        if (status != 'all') 'status': status,
        if (sort != 'added') 'sort': sort,
      },
    ),
  );
  Future<CatalogBook> book(String id) async => CatalogBook.fromJson(
    await api.get(Operation.bookDetail, path: {'id': id}),
  );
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
