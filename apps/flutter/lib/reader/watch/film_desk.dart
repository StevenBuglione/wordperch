import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../data/api.dart';
import '../../data/catalog.dart';
import '../../data/discovery.dart';
import '../../data/films.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'words.dart';

typedef LinkedBook = ({CatalogBook book, String? line});

CatalogBook bookOfFilm(VideoBook one) => CatalogBook.fromJson({
  'id': one.book,
  'title': one.title,
  'author': one.author,
  'library': '',
});

class FilmDesk extends ChangeNotifier {
  FilmDesk(this.session, this.work) {
    session.films.addListener(_moved);
    unawaited(load());
  }
  final LibrarySession session;
  final String work;

  VideoWork? _found;
  Object? _problem;
  final _books = <String, Details>{};
  bool _closed = false;
  int _turn = 0;

  VideoWork? get found => _found;
  Object? get problem => _found == null ? _problem : null;
  Films get films => session.films;

  Future<void> load() async {
    final turn = ++_turn;
    try {
      final found = await films.about(work);
      if (_closed || turn != _turn) return;
      final first = _found == null;
      _found = found;
      _problem = null;
      notifyListeners();
      if (first) await _read(found);
    } on ApiFailure catch (failure) {
      if (_closed || turn != _turn) return;
      _problem = failure;
      notifyListeners();
    }
  }

  void _moved() => unawaited(load());

  Future<void> _read(VideoWork found) async {
    for (final one in found.books.take(3)) {
      try {
        final told = await session.catalog.details(one.book);
        if (_closed) return;
        _books[one.book] = Details.fromJson(told);
        notifyListeners();
      } on ApiFailure catch (_) {}
    }
  }

  LinkedBook linked(ReaderStrings words, VideoBook one) {
    final told = _books[one.book];
    final book = told?.book;
    if (told == null || book == null) {
      return (book: bookOfFilm(one), line: null);
    }
    final line = book.percent >= 100
        ? words.watchReadAll
        : book.percent > 0 && told.current >= 0
        ? words.watchReadPlace(told.current + 1, told.chapters.length)
        : null;
    return (book: book, line: line);
  }

  List<VideoCard> get episodes => [
    for (final season in _found?.seasons ?? const <VideoSeason>[])
      ...season.episodes,
  ];

  VideoCard? get plays {
    final found = _found;
    if (found == null) return null;
    if (!found.card.isSeries) return found.file == null ? null : found.card;
    final all = episodes;
    return all.where((one) => one.work == found.next).firstOrNull ??
        all.firstOrNull;
  }

  String playName(ReaderStrings words, VideoCard card) {
    final which = card.within?.short(words);
    if (which == null) {
      return card.started ? words.libraryBookResume : words.settingsPlay;
    }
    return card.started
        ? words.watchResumeWhich(which)
        : words.watchPlayWhich(which);
  }

  String playSpoken(ReaderStrings words, VideoCard card) => [
    playName(words, card),
    ?card.within?.long(words),
    ?card.left(words),
  ].join(', ');

  int seasonNow(VideoWork found) {
    final next = plays?.work;
    final at = found.seasons.indexWhere(
      (season) => season.episodes.any((one) => one.work == next),
    );
    return at < 0 ? 0 : at;
  }

  @override
  void dispose() {
    _closed = true;
    session.films.removeListener(_moved);
    super.dispose();
  }
}
