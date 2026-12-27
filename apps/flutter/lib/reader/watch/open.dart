import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/films.dart';
import '../../data/remote.dart';
import '../../data/watching.dart';
import '../../ui/glass_menu.dart';
import '../collection_chrome.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'couch_film.dart';
import 'couch_player.dart';
import 'film_desk.dart';
import 'film_face.dart';
import 'film_panels.dart' show FilmExit;
import 'film_route.dart';
import 'film_run.dart';
import 'inline_player.dart';
import 'phone_film.dart';
import 'phone_player.dart';
import 'play_on_tv.dart';
import 'words.dart';

Future<void> openFilm(
  BuildContext context,
  LibrarySession session,
  VideoCard card,
  BookAction book,
) async {
  final couch = displayOf(context).couch;
  final work = card.within?.series ?? card.work;
  final title = filmName(context.words, card);
  await showPage<void>(
    context,
    couch
        ? CouchFilm(session, work, title, book)
        : CollectionDock.browse(context, PhoneFilm(session, work, title, book)),
    location: ReaderLocation(['watch', work], title),
  );
}

Future<void> playFilm(
  BuildContext context,
  LibrarySession session,
  VideoCard card,
  BookAction book, {
  bool trailer = false,
  bool beginning = false,
  bool rises = false,
  bool rests = false,
  Duration? from,
  String? on,
}) async {
  final couch = displayOf(context).couch;
  if (session.filmRun.value case final run?) {
    if (trailer) {
      unawaited(run.watching.pause());
    } else if (!beginning &&
        from == null &&
        run.watching.card?.work == card.work) {
      return openRun(context, session, run);
    } else {
      unawaited(run.close());
    }
  }
  final player =
      session.films.player?.call() ??
      makeFilmPlayer(session.films.subtitlesOf, couch: couch);
  final watching = Watching(session.films, player);
  final Route<FilmExit> route;
  if (couch) {
    route = PageRouteBuilder(
      settings: const RouteSettings(name: 'film'),
      transitionDuration: Duration.zero,
      reverseTransitionDuration: Duration.zero,
      pageBuilder: (_, _, _) => CouchPlayer(
        session,
        card,
        watching,
        trailer: trailer,
        beginning: beginning,
        from: from,
      ),
    );
  } else {
    final run = FilmRun(session, watching);
    if (!trailer) _pocket(context, run);
    route = FilmRoute(
      seats: session.filmSeats,
      rises: rises,
      reduced: MediaQuery.disableAnimationsOf(context),
      landing: run.leave,
      lifted: run.hands.lift,
      arrived: run.sit,
      gone: run.hands.land,
      page: (_) => PhonePlayer(
        session,
        card,
        run,
        trailer: trailer,
        beginning: beginning,
        rests: rests,
        from: from,
      ),
    );
  }
  final exit = await Navigator.of(
    context,
    rootNavigator: true,
  ).push<FilmExit>(route);
  if (exit == null || !context.mounted) return;
  final last = watching.card ?? card;
  switch (exit) {
    case FilmExit.page when on != (last.within?.series ?? last.work):
      await openFilm(context, session, last, book);
    case FilmExit.page:
      return;
    case FilmExit.book:
      final linked = watching.about?.books.firstOrNull;
      if (linked == null) return;
      book(bookOfFilm(linked));
  }
}

void _pocket(BuildContext context, FilmRun run) {
  final overlay = Navigator.of(context, rootNavigator: true).overlay;
  if (overlay == null) return;
  run.hands.keep(
    overlay,
    (_) => FilmFace.pocket(run.watching.player, run.hands),
  );
}

Future<void> openRun(
  BuildContext context,
  LibrarySession session,
  FilmRun run,
) async {
  final card = run.watching.card;
  if (card == null || !run.small || run.hands.staged) return;
  run.expand();
  await Navigator.of(context, rootNavigator: true).push<void>(
    FilmRoute(
      seats: session.filmSeats,
      rises: true,
      runs: true,
      reduced: MediaQuery.disableAnimationsOf(context),
      landing: run.leave,
      lifted: run.hands.lift,
      arrived: run.sit,
      gone: run.hands.land,
      page: (_) => PhonePlayer(session, card, run, runs: true),
    ),
  );
}

Future<void> watchHere(
  BuildContext context,
  LibrarySession session,
  RemoteFilmNow film,
  BookAction book,
) async {
  try {
    final found = await session.films.about(film.work);
    if (!context.mounted) return;
    await playFilm(
      context,
      session,
      found.card,
      book,
      trailer: film.trailer,
      from: film.at,
    );
  } on ApiFailure catch (failure) {
    if (context.mounted) toast(context, humanError(failure));
  }
}

Future<void> watchOnTv(
  BuildContext context,
  LibrarySession session,
  String work,
  BookAction book, {
  required Future<void> Function() home,
}) async {
  final found = await session.films.about(work);
  if (found.file == null) return;
  await home();
  if (!context.mounted) return;
  unawaited(playFilm(context, session, found.card, book));
}

enum _Way { page, beginning, seen, unseen, hide, allow }

Future<void> showFilmMenu(
  BuildContext anchor,
  LibrarySession session,
  VideoCard card,
  BookAction book, {
  bool page = true,
  bool? offTv,
  String? tvWork,
  VoidCallback? changed,
}) async {
  final w = anchor.words;
  final tvs = card.isSeries || session.api.isDisplay
      ? const <RemoteNow>[]
      : [
          for (final tv in filmTvs(session))
            if (tv.film?.work != card.work) tv,
        ];
  final chosen = await showGlassMenu<Object>(
    anchor,
    dismiss: w.commonClose,
    width: displayOf(anchor).couch ? 520 : 286,
    items: [
      for (final tv in tvs) GlassMenuItem(tv, w.watchPlayOn(tv.name), Icons.tv),
      if (page)
        GlassMenuItem(
          _Way.page,
          card.within == null && !card.isSeries
              ? w.watchFilmPage
              : w.watchSeriesPage,
          Icons.info_outline,
        ),
      if (card.started && !card.isSeries)
        GlassMenuItem(_Way.beginning, w.watchBeginning, Icons.replay),
      if (!card.isSeries)
        card.seen
            ? GlassMenuItem(_Way.unseen, w.watchMarkUnwatched, Icons.close)
            : GlassMenuItem(_Way.seen, w.watchMarkWatched, Icons.check),
      if (offTv != null && !session.api.isDisplay)
        offTv
            ? GlassMenuItem(_Way.allow, w.watchAllowOnTv, Icons.tv)
            : GlassMenuItem(_Way.hide, w.watchHideOnTv, Icons.tv_off),
    ],
  );
  if (chosen == null || !anchor.mounted) return;
  if (chosen is RemoteNow) {
    await playOnTv(anchor, session, chosen, card);
    return;
  }
  final films = session.films;
  switch (chosen as _Way) {
    case _Way.page:
      return openFilm(anchor, session, card, book);
    case _Way.beginning:
      await playFilm(anchor, session, card, book, beginning: true);
    case _Way.seen || _Way.unseen:
      await films.watched(card.work, watched: chosen == _Way.seen);
    case _Way.hide || _Way.allow:
      await films.keepOffTv(tvWork ?? card.work, off: chosen == _Way.hide);
  }
  changed?.call();
}
