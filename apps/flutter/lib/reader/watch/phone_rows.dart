import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../collection_chrome.dart';
import '../components.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'book_films.dart';
import 'open.dart';
import 'phone_cards.dart';
import 'phone_shelf.dart';
import 'picture.dart';
import 'plays_on_tv.dart';
import 'with_films.dart';

class PhoneWatching extends StatelessWidget {
  const PhoneWatching(this.session, this.book, {super.key});
  final LibrarySession session;
  final BookAction book;

  static const _width = 260.0;

  @override
  Widget build(BuildContext context) => WithFilms(session.films, (context) {
    final going = session.films.going;
    final tv = PlaysOnTv(session, book);
    if (going.isEmpty) return tv;
    final row = Padding(
      padding: const EdgeInsets.only(top: 46),
      child: PhoneLane(
        context.words.watchContinue,
        width: _width,
        count: going.length,
        cell: (context, i) => filmStill(
          context,
          session.films,
          going[i],
          width: _width,
          open: () => unawaited(playFilm(context, session, going[i], book)),
          hold: (cell) =>
              unawaited(showFilmMenu(cell, session, going[i], book)),
        ),
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [tv, row],
    );
  });
}

class PhoneFilms extends StatelessWidget {
  const PhoneFilms(this.session, this.book, {super.key});
  final LibrarySession session;
  final BookAction book;

  static const _width = 116.0;

  static String title(ReaderStrings words, Films films) =>
      switch ((films.films, films.series)) {
        (true, false) => words.watchFilms,
        (false, true) => words.watchTvSeries,
        _ => words.watchFilmsAndSeries,
      };

  @override
  Widget build(BuildContext context) => WithFilms(session.films, (context) {
    final films = session.films, newest = films.newest;
    if (!films.any || newest.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(top: 42),
      child: PhoneLane(
        title(context.words, films),
        width: _width,
        count: newest.length,
        all: () => unawaited(
          showPage<void>(
            context,
            CollectionDock.browse(context, PhoneFilmShelf(session, book)),
            location: const ReaderLocation(['films'], 'Films'),
          ),
        ),
        cell: (context, i) => PhonePoster(
          films,
          newest[i],
          _width,
          open: () => unawaited(openFilm(context, session, newest[i], book)),
          hold: (cell) =>
              unawaited(showFilmMenu(cell, session, newest[i], book)),
        ),
      ),
    );
  });
}

class PhoneFilmsOfBook extends StatelessWidget {
  const PhoneFilmsOfBook(this.session, this.of, this.book, {super.key});
  final LibrarySession session;
  final String of;
  final BookAction book;

  static const _widest = 420.0;

  @override
  Widget build(BuildContext context) => FilmsOfBook(
    session,
    of,
    builder: (context, shown) {
      final words = context.words;
      final whole = math.min(pageRoom(context), _widest);
      final width = shown.length == 1 ? whole : whole * .82;
      return Padding(
        padding: const EdgeInsets.only(top: 36, bottom: 8),
        child: PhoneLane(
          words.watchFromBook,
          width: width,
          count: shown.length,
          cell: (context, i) => StillCard(
            name: [shown[i].card.title, shown[i].line(words)].join(', '),
            open: () => shown[i].open(context, session, book),
            width: width,
            over: shown[i].line(words),
            title: shown[i].card.title,
            child: FilmPicture.wide(session.films, shown[i].card, width: width),
          ),
        ),
      );
    },
  );
}
