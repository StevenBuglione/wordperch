import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../ui/couch/grid.dart';
import '../front/couch/hold_hint.dart';
import '../front/couch/look.dart';
import '../front/couch/shelved.dart';
import '../front/couch/shelved_grid.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'couch_cards.dart';
import 'film_feed.dart';
import 'open.dart';
import 'words.dart';

class CouchFilmShelf extends StatelessWidget {
  const CouchFilmShelf(
    this.session,
    this.feed,
    this.book, {
    required this.memory,
    required this.missed,
    this.handle,
    super.key,
  });
  final LibrarySession session;
  final FilmFeed feed;
  final BookAction book;
  final Object memory;
  final CouchGridHandle? handle;
  final Widget Function(Object? problem, VoidCallback retry) missed;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: feed,
    builder: (context, _) {
      if (feed.waiting) {
        return const SliverToBoxAdapter(
          child: SizedBox(height: 420, child: CouchWaiting()),
        );
      }
      if (feed.empty) return missed(feed.problem, feed.retry);
      final words = context.words;
      return shelvedGrid(
        context,
        ShelvedLook.books,
        memory: memory,
        count: feed.count,
        id: feed.shown,
        handle: handle,
        reached: feed.reached,
        name: (i) => filmSpoken(words, feed.at(i)),
        open: (i) => unawaited(openFilm(context, session, feed.at(i), book)),
        hold: (cell, i) =>
            unawaited(showFilmMenu(cell, session, feed.at(i), book)),
        cell: (context, i) => HoldHint(
          session,
          child: FilmPoster(session.films, feed.at(i), ShelvedLook.wide),
        ),
      );
    },
  );
}
