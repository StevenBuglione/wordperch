import 'dart:async';

import 'package:flutter/widgets.dart';

import '../../../data/api.dart';
import '../../../data/catalog.dart';
import '../../../data/discovery.dart';
import '../../../domain/about_time.dart';
import '../../book_overview.dart';
import '../../device_style.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../series_order.dart';

class BookTale {
  const BookTale(
    this.book, {
    this.about,
    this.genres = const [],
    this.year,
    this.words,
    this.series,
    this.number,
    this.owned = 0,
  });
  factory BookTale.of(CatalogBook book) => BookTale(
    book,
    year: book.firstPublished ?? book.year,
    words: book.words,
    series: book.series,
    number: book.number,
  );
  factory BookTale.light(CatalogBook book, Json found) {
    final known = CatalogBook.fromJson({
      ...found,
      'library': found['library'] ?? book.library,
    });
    return BookTale(
      book,
      about: _plain(found['summary']),
      genres: (found['genres'] as List? ?? const [])
          .whereType<String>()
          .take(2)
          .toList(),
      year: known.firstPublished ?? book.firstPublished ?? known.year,
      words: book.words ?? known.words,
      series: known.series,
      number: known.number,
    );
  }
  factory BookTale.whole(CatalogBook book, Details details) {
    final about = details.about, series = details.series;
    return BookTale(
      book,
      about: SeriesOrder.before(details) == null
          ? _plain(about['summary'])
          : null,
      genres: details.genres.take(2).toList(),
      year:
          details.book.firstPublished ??
          book.firstPublished ??
          details.book.year ??
          about['year'] as int?,
      words: about['words'] as int? ?? details.book.words ?? book.words,
      series: series['name'] as String? ?? details.book.series,
      number: series['number'] as num? ?? details.book.number,
      owned: (series['books'] as List? ?? const []).length,
    );
  }

  final CatalogBook book;
  final String? about, series;
  final List<String> genres;
  final int? year, words;
  final num? number;
  final int owned;

  static String? _plain(Object? words) {
    if (words is! String) return null;
    final line = words.replaceAll(RegExp(r'\s+'), ' ').trim();
    return line.isEmpty ? null : line;
  }

  String? length(BuildContext context) => _about(
    context.words,
    StyleScope.pace(context).minutes(words, book.minutes),
  );

  static String? _about(ReaderStrings words, int? minutes) =>
      switch (AboutTime.of(minutes)) {
        null => null,
        AboutTime(hours: 1) => words.couchAboutAnHour,
        AboutTime(:final hours) when hours > 1 => words.couchAboutHours(
          '$hours',
        ),
        AboutTime(:final minutes) => words.couchAboutMinutes('$minutes'),
      };

  static final _saysSeries = RegExp(
    r'\b(series|serie|saga|trilog\w+|cycle|ciclo|chronicles|cr[oó]nicas)\b',
    caseSensitive: false,
  );

  static String heading(ReaderStrings words, String? name) => name == null
      ? words.librarySeries
      : _saysSeries.hasMatch(name)
      ? name
      : words.couchSeriesNamed(name);

  String? place(ReaderStrings words, {bool short = false}) {
    final name = series, at = number;
    if (name == null) return null;
    if (at == null) return name;
    final book = at == at.roundToDouble() ? '${at.toInt()}' : '$at';
    return short || _saysSeries.hasMatch(name)
        ? words.couchBookOf(name, book)
        : words.couchBookOfSeries(name, book);
  }
}

class BookTales {
  BookTales._(this._session);
  factory BookTales.of(LibrarySession session) =>
      _all[session] ??= BookTales._(session);

  static final _all = Expando<BookTales>();
  static const _most = 160;
  final LibrarySession _session;
  final _known = <String, BookTale>{};
  final _asked = <String, Future<BookTale>>{};

  static bool prepared(CatalogBook book) =>
      book.wordsLeft != null || book.chapters != null;

  BookTale now(CatalogBook book) => _known[book.id] ?? BookTale.of(book);
  bool knows(CatalogBook book) => _known.containsKey(book.id);

  Future<BookTale> read(CatalogBook book) => _asked[book.id] ??= _read(book)
      .then((tale) {
        if (_known.length >= _most) _known.remove(_known.keys.first);
        return _known[book.id] = tale;
      }, onError: (_) => BookTale.of(book))
      .whenComplete(() => unawaited(_asked.remove(book.id)));

  Future<BookTale> _read(CatalogBook book) async {
    if (_known[book.id] case final tale?) return tale;
    final api = _session.api;
    if (_session.offline) return BookTale.of(book);
    if (prepared(book)) {
      final found = await _session.catalog.details(book.id);
      return BookTale.whole(book, Details.fromJson(found));
    }
    try {
      final found = await api.get(Operation.bookDetail, path: {'id': book.id});
      return BookTale.light(book, found);
    } on ApiFailure catch (failure) {
      if (failure.status != 404) rethrow;
      return BookTale.of(book);
    }
  }
}
