import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'book_films.dart';
import 'couch_cards.dart';
import 'open.dart';
import 'picture.dart';
import 'words.dart';

class CouchWatching extends StatelessWidget {
  const CouchWatching(this.session, this.book, {super.key});
  final LibrarySession session;
  final BookAction book;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session.films,
    builder: (context, _) {
      final going = session.films.going;
      if (going.isEmpty) return const SizedBox.shrink();
      final words = context.words;
      return FilmLane(
        words.watchContinue,
        count: going.length,
        size: WideCard.home,
        id: (i) => going[i].within?.series ?? going[i].work,
        name: (i) => filmSpoken(words, going[i]),
        open: (i) => unawaited(playFilm(context, session, going[i], book)),
        hold: (cell, i) =>
            unawaited(showFilmMenu(cell, session, going[i], book)),
        cell: (context, i) => watchingCard(context, session.films, going[i]),
      );
    },
  );
}

class CouchFilmsOfBook extends StatelessWidget {
  const CouchFilmsOfBook(this.session, this.of, this.book, {super.key});
  final LibrarySession session;
  final String of;
  final BookAction book;

  @override
  Widget build(BuildContext context) => FilmsOfBook(
    session,
    of,
    builder: (context, shown) {
      final words = context.words;
      return FilmLane(
        words.watchFromBook,
        count: shown.length,
        size: WideCard.home,
        room: 260,
        memory: ('films of', of),
        name: (i) => [shown[i].card.title, shown[i].line(words)].join(', '),
        open: (i) => shown[i].open(context, session, book),
        cell: (context, i) => WideCard(
          picture: FilmPicture.wide(
            session.films,
            shown[i].card,
            width: WideCard.home.width,
          ),
          size: WideCard.home,
          over: shown[i].line(words),
          title: shown[i].card.title,
        ),
      );
    },
  );
}
