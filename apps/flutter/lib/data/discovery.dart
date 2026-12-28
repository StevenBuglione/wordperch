import '../domain/book_outline.dart';
import '../domain/printed_chapters.dart';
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
      linkAgain = result.linkAgain ?? const [],
      lastReadAt = [result.featured, ...?result.reading]
          .map((book) => book?.lastReadAt)
          .nonNulls
          .fold(null, (last, at) => last == null || at > last ? at : last),
      arriving = Arrival.of(
        result.arriving,
        result.arrivingFrom,
        result.silentForAWhile,
      ),
      notes = [for (final n in result.notes) n.toJson()],
      catchUp = [
        for (final c in result.catchUp ?? const <wire.CatchUp>[]) c.toJson(),
      ],
      highlight = result.highlight,
      helpers = result.helpers,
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
    askBook = (featured?.begun ?? false) ? featured : reading.firstOrNull;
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
    add('also', '', reading.where((b) => b.id != featured?.id).toList());
    add('upnext', '', upNext);
    final seen = {
      featured?.id,
      ...reading.map((b) => b.id),
      ...upNext.map((b) => b.id),
    };
    add('recent', '', titles.where((b) => !seen.contains(b.id)).toList());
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
  static const _evening = 180;

  CatalogBook? get shortRead {
    final waiting = [
      for (final rows in groups.values)
        for (final row in rows)
          for (final book in row.books)
            if (book.status == 'unread' && book.id != featured?.id) book,
    ];
    bool short(CatalogBook book) => (book.minutes ?? _evening + 1) <= _evening;
    return waiting.where(short).firstOrNull ?? waiting.firstOrNull;
  }

  bool get hasBooks => featured != null || groups.isNotEmpty;
  final String readerName;
  final int? lastReadAt;
  final String? deviceName;
  final bool canRead, offline, noLibrary;
  final Arrival? arriving;
  final List<String> linkAgain;
  final List<Json> notes, catchUp;
  final wire.HomeHighlight? highlight;
  final wire.HomeHelpers? helpers;
  final String? passage;
  final int? passageChapter;
  late final List<CatalogBook> upNext, titles, reading;
  late final CatalogBook? featured, askBook;
  late final HomeReturn? returning;
  final groups = <String, List<BookRow>>{};

  static Future<Discovery> load(Api api, {String? language}) async => Discovery(
    await ApiCalls(api).readerHome(
      utcOffset: DateTime.now().timeZoneOffset.inMinutes,
      language: language,
    ),
  );
}

class Details {
  Details.fromJson(Json data, {this.recording})
    : book = CatalogBook.fromJson({
        ...data['book'] as Json,
        'unavailable': data['unavailable'],
      }),
      canRead = data['canRead'] == true,
      shared = data['shared'] == true,
      sections = items(data, 'sections'),
      notes = items(data, 'notes'),
      contents = items(data, 'contents'),
      _stopped = (data['book'] as Json)['sectionHref'] as String?,
      _told = (data['printedChapters'] as List?)?.cast<Json>(),
      enrichments = items(data, 'enrichments'),
      copies = [
        for (final copy in items(data, 'copies')) wire.BookCopy.fromJson(copy),
      ],
      unavailable = data['unavailable'] == true,
      about = data['about'] as Json? ?? {},
      series = data['series'] as Json? ?? {};
  final CatalogBook book;
  final wire.AudiobookDetails? recording;
  final bool canRead, shared, unavailable;
  final List<wire.BookCopy> copies;
  bool get opens => canRead || book.recorded && book.recording!.playable;
  final List<Json> sections, notes, contents, enrichments;
  final String? _stopped;
  final List<Json>? _told;
  final Json about, series;

  late final printed = PrintedChapters.of(
    contents: contents,
    sections: sections,
    files: [for (final one in sections) one['href'] as String],
    told: _told,
  );

  late final List<Json> chapters = switch (printed) {
    null => [
      for (final one in sections)
        if (one['chapter'] is int) {...one, 'chapter': _said(one)},
    ],
    final printed => [
      for (final chapter in printed.all) _row(printed, chapter),
    ],
  };

  late final int current = switch (printed) {
    null => _filed,
    _ when book.percent <= 0 => -1,
    final printed => switch (printed.named(
      book.chapterTitle ?? '',
      sections.indexWhere((one) => one['href'] == _stopped),
    )) {
      final at when at >= 0 => at,
      _ => printed.all.indexWhere((one) => one.holds(_reached(printed))),
    },
  };

  int? _said(Json section) {
    final title = (section['title'] as String?)?.trim() ?? '';
    return title.isEmpty && book.recorded
        ? section['chapter'] as int
        : saidNumber(title);
  }

  int get _filed {
    final here = sections
        .where((one) => one['chapter'] != null)
        .where((one) => one['chapter'] == book.chapter)
        .firstOrNull;
    return chapters.indexWhere((one) => one['href'] == here?['href']);
  }

  double get currentShare => switch (printed) {
    final printed? when current >= 0 => printed.shareRead(
      printed.all[current],
      _reached(printed),
    ),
    _ => 0,
  };

  BookPoint _reached(PrintedChapters printed) =>
      printed.pointAt(book.percent / 100);

  Json _row(PrintedChapters printed, PrintedChapter chapter) {
    final amount = printed.between(chapter.from, chapter.to);
    final heading = chapterHeading(chapter.title);
    return {
      'href': printed.placeOf(chapter),
      'chapter': chapter.number,
      'title': heading?.name ?? chapter.title,
      'length': amount.letters,
      'words': amount.words,
      'minutes': amount.minutes,
      'completed': printed.finished(chapter),
      'notes': notes.where((note) => _notedIn(printed, chapter, note)).length,
    };
  }

  static bool _notedIn(
    PrintedChapters printed,
    PrintedChapter chapter,
    Json note,
  ) => switch ((note['href'] as String? ?? '').split('#')) {
    [final href, final at] when int.tryParse(at) != null => identical(
      printed.holding(href, int.parse(at)),
      chapter,
    ),
    _ => false,
  };
}
