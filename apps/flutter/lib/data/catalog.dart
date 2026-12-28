import 'dart:typed_data';

import '../domain/book_outline.dart';
import '../domain/letter_steps.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' as wire;
import 'arrival.dart';
import 'cover_size.dart';
import 'lending.dart';
import 'recorded_copy.dart';

class ReaderIdentity {
  ReaderIdentity.fromJson(Json data)
    : id = data['id'] as String,
      name = data['name'] as String,
      role = data['role'] as String,
      libraryAvailable = data['libraryAvailable'] != false,
      wordPerchAccount = data['wordPerchAccount'] == true,
      finishAccount = data['finishAccount'] == true,
      helpers = data['helpers'] == true,
      username = data['username'] as String?,
      permissions = Map.unmodifiable(
        data['permissions'] as Json? ?? const <String, dynamic>{},
      );
  final String id, name, role;
  final String? username;
  final bool libraryAvailable, wordPerchAccount, finishAccount, helpers;
  final Json permissions;
  bool get canAsk => permissions['intelligence'] != false;
}

class Accounts {
  const Accounts(this.api);
  final Api api;
  Future<String> status() async =>
      (await ApiCalls(api).setupStatus()).state.wire;
  Future<String?> codeCommand() async =>
      (await ApiCalls(api).setupStatus()).codeCommand;
  Future<ReaderIdentity> me() async =>
      ReaderIdentity.fromJson(await api.get(Operation.currentOwner));
  Future<void> signOut() => api.signOut();
}

String _standing(String? said, {required int percent, int? finishedAt}) =>
    said ??
    (finishedAt != null || percent >= 100
        ? 'finished'
        : percent > 0
        ? 'reading'
        : 'unread');

bool _drawn(String? state) => state == 'none' || state == 'replaced';

class CoverRef {
  const CoverRef({
    required this.id,
    required this.title,
    this.author,
    this.status = 'unread',
    this.percent = 0,
    this.named = true,
    this.drawn = false,
    this.recorded = false,
  });
  CoverRef.wire(wire.CoverBook book)
    : named = true,
      recorded = false,
      drawn = _drawn(book.coverState?.wire),
      id = book.id,
      title = book.title,
      author = book.author,
      status = book.status.wire,
      percent = book.progressPercent ?? 0;
  CoverRef.of(CatalogBook book)
    : named = true,
      recorded = book.recorded,
      drawn = book.drawn,
      id = book.id,
      title = book.title,
      author = book.author,
      status = book.status,
      percent = book.percent;
  final String id, title, status;
  final String? author;
  final int percent;
  final bool named, drawn, recorded;
}

class BookWriter {
  const BookWriter(this.id, this.name);
  final String id, name;

  static List<BookWriter> all(List<wire.BookAuthor>? authors) => [
    for (final author in authors ?? const <wire.BookAuthor>[])
      BookWriter('${author.id.value}', author.name_),
  ];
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
      chapterTitle = book['chapterTitle'] as String?,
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
      status = _standing(
        book['status'] as String?,
        percent: book['progressPercent'] as int? ?? 0,
        finishedAt: book['finishedAt'] as int?,
      ),
      coverState = book['coverState'] as String?,
      rating = book['rating'] as String?,
      finishedAt = book['finishedAt'] as int?,
      firstPublished = book['firstPublished'] as int?,
      chapterWordsLeft = book['chapterWordsLeft'] as int?,
      edition = book['editionId'] as String?,
      writers = [
        for (final row in book['authors'] as List<Object?>? ?? const [])
          if (row case {'id': final Object id, 'name': final String name})
            BookWriter('$id', name),
      ],
      startedIn = book['startedIn'] as String?,
      recording = switch (book['recording']) {
        final Json copy => RecordedCopy.of(wire.BookRecording.fromJson(copy)),
        _ => null,
      },
      estimate = book['estimate'] == true,
      unavailable = book['unavailable'] == true,
      percent = book['progressPercent'] as int? ?? 0;

  CatalogBook.shelf(wire.ShelfBook book)
    : id = book.id,
      title = book.title,
      loan = null,
      chapter = null,
      chapterTitle = null,
      chapters = null,
      minutes = null,
      minutesLeft = null,
      words = book.words,
      wordsLeft = book.wordsLeft,
      coverState = book.coverState?.wire,
      rating = book.rating?.wire,
      finishedAt = book.finishedAt,
      firstPublished = book.firstPublished,
      chapterWordsLeft = null,
      edition = null,
      writers = BookWriter.all(book.authors),
      library = book.library,
      author = book.author,
      series = book.series,
      seriesId = book.seriesId?.value.toString(),
      number = book.number,
      year = book.year,
      status = _standing(
        book.status?.wire,
        percent: book.progressPercent ?? 0,
        finishedAt: book.finishedAt,
      ),
      startedIn = book.startedIn,
      recording = RecordedCopy.of(book.recording),
      estimate = book.estimate ?? false,
      unavailable = book.unavailable ?? false,
      percent = book.progressPercent ?? 0;

  CatalogBook.home(wire.HomeBook book)
    : id = book.id,
      title = book.title,
      loan = book.loan,
      chapter = book.chapter,
      chapterTitle = book.chapterTitle,
      chapters = book.chapters,
      minutes = book.minutes,
      minutesLeft = book.minutesLeft,
      words = book.words,
      wordsLeft = book.wordsLeft,
      coverState = book.coverState?.wire,
      rating = book.rating?.wire,
      finishedAt = book.finishedAt,
      firstPublished = book.firstPublished,
      chapterWordsLeft = book.chapterWordsLeft,
      edition = book.editionId,
      writers = BookWriter.all(book.authors),
      library = book.library,
      author = book.author,
      series = null,
      seriesId = null,
      number = null,
      year = null,
      status = _standing(
        null,
        percent: book.progressPercent,
        finishedAt: book.finishedAt,
      ),
      startedIn = book.startedIn,
      recording = RecordedCopy.of(book.recording),
      estimate = book.estimate ?? false,
      unavailable = false,
      percent = book.progressPercent;
  final BorrowedCopy? loan;
  final RecordedCopy? recording;
  bool get recorded => recording?.alone ?? false;
  bool get silent => recorded && !recording!.playable;
  RecordedCopy? get heard => switch (recording) {
    final copy? when copy.alone || copy.latest && copy.playable => copy,
    _ => null,
  };
  final String id, title, library, status;
  final String? author, series, seriesId;
  final num? number;
  String? get volumeNumber =>
      number?.toString().replaceFirst(RegExp(r'\.0$'), '');
  final int? year, chapter, chapters, minutes, minutesLeft, words, wordsLeft;
  final int? finishedAt, firstPublished, chapterWordsLeft;
  final String? rating, coverState, edition;
  bool get drawn => _drawn(coverState);
  bool? get original => switch (coverState) {
    'original' => true,
    'replaced' => false,
    _ => null,
  };
  final List<BookWriter> writers;
  final int percent;
  bool get finished => status == 'finished';
  bool get begun => begunAt(percent);
  bool begunAt(int percent) => percent > 0 && percent < 100 && !finished;
  final String? startedIn, chapterTitle;
  int? get chapterSaid => saidNumber(chapter, chapterTitle);
  final bool estimate, unavailable;
  int? get share => startedIn == null && percent > 0 ? percent : null;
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
          'listening': ?c.listening,
        },
        null => const {},
      },
      syncing = data.syncing?.toJson(),
      arriving = Arrival.of(
        data.arriving,
        data.arrivingFrom,
        data.silentForAWhile,
      ),
      letters = switch (data.letters) {
        final marks? => LetterSteps([
          for (final mark in marks) (letter: mark.letter, at: mark.at),
        ]),
        null => null,
      },
      libraries = data.libraries;
  final List<CatalogBook> books;
  final String? cursor;
  final int? total;
  final Map<String, int> counts;
  final Json? syncing;
  final Arrival? arriving;
  final LetterSteps? letters;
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
    String? genre,
    String query = '',
    String status = 'all',
    String sort = 'added',
    int? wpm,
    bool letters = false,
    int? at,
  }) async => ShelfPage(
    await ApiCalls(api).readerShelf(
      cursor: cursor,
      series: series,
      author: author,
      shelf: shelf,
      genre: genre,
      wpm: wpm,
      query: query.trim().isEmpty ? null : query.trim(),
      status: status == 'all' ? null : status,
      sort: sort == 'added' ? null : sort,
      letters: letters ? 'true' : null,
      at: at,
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
  Future<Uint8List?> cover(String id, {String? size}) async {
    final result = await api.call(
      Operation.bookCover,
      path: {'id': id},
      query: {'size': ?size ?? (api.isDisplay ? 'medium' : null)},
      allow: {404},
    );
    return result.status == 404 ? null : result.bytes;
  }

  Future<SizedCover> coverAt(String id, CoverSize size) async {
    final asked = size.asked;
    if (asked == null) return (bytes: await cover(id), size: size);
    try {
      final (:reply, :tag) = await sizedCover(id, asked);
      return (
        bytes: reply.status == 404 ? null : reply.bytes,
        size: CoverSize.given(size, tag),
      );
    } on ApiFailure catch (failure) {
      if (failure.status != 400 && failure.status != 422) rethrow;
      return (bytes: await cover(id), size: CoverSize.whole);
    }
  }

  Future<({Reply reply, String? tag})> sizedCover(
    String id,
    String size, {
    String? known,
  }) async {
    final reply = await api.call(
      Operation.bookCover,
      path: {'id': id},
      query: {'size': size},
      known: known,
      allow: {404, if (known != null) 304},
    );
    return (reply: reply, tag: reply.headers['etag']);
  }
}

extension SeriesNumbers on List<CatalogBook> {
  String? numberAt(int index) =>
      this[index].volumeNumber ??
      (any((book) => book.number != null) ? null : '${index + 1}');
}
