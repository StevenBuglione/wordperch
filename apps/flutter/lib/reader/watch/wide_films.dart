import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'film_feed.dart';
import 'open.dart';
import 'phone_cards.dart';

class WideFilms extends StatefulWidget {
  const WideFilms(
    this.session,
    this.book, {
    required this.order,
    required this.across,
    required this.side,
    required this.space,
    super.key,
  });
  final LibrarySession session;
  final BookAction book;
  final FilmOrder order;
  final int across;
  final double side, space;

  @override
  State<WideFilms> createState() => _WideFilmsState();
}

class _WideFilmsState extends State<WideFilms> {
  late FilmFeed _feed = _asked();

  FilmFeed _asked() => FilmFeed(widget.session.films, order: widget.order);

  @override
  void didUpdateWidget(WideFilms old) {
    super.didUpdateWidget(old);
    if (old.order == widget.order) return;
    _feed.dispose();
    _feed = _asked();
  }

  @override
  void dispose() {
    _feed.dispose();
    super.dispose();
  }

  Widget _instead(Widget child) => SliverToBoxAdapter(
    child: Padding(
      padding: const EdgeInsets.only(top: 24),
      child: Center(child: child),
    ),
  );

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _feed,
    builder: (context, _) {
      if (_feed.waiting) {
        return _instead(const CircularProgressIndicator.adaptive());
      }
      if (_feed.empty) {
        final problem = _feed.problem;
        return _instead(
          problem == null
              ? Notice(context.words.watchEmpty)
              : Notice(humanError(problem), retry: _feed.retry),
        );
      }
      return SliverPadding(
        padding: EdgeInsets.symmetric(horizontal: widget.side),
        sliver: SliverGrid.builder(
          gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
            crossAxisCount: widget.across,
            crossAxisSpacing: widget.space,
            mainAxisSpacing: widget.space + 4,
            childAspectRatio: 2 / 3,
          ),
          itemCount: _feed.count,
          findChildIndexCallback: _feed.placeOf,
          itemBuilder: (context, i) => LayoutBuilder(
            key: ValueKey(_feed.at(i).work),
            builder: (context, room) => _poster(context, i, room.maxWidth),
          ),
        ),
      );
    },
  );

  Widget _poster(BuildContext context, int i, double width) {
    _feed.reached(i);
    final card = _feed.at(i), session = widget.session;
    return PhonePoster(
      session.films,
      card,
      width,
      open: () => unawaited(openFilm(context, session, card, widget.book)),
      hold: (cell) => unawaited(showFilmMenu(cell, session, card, widget.book)),
    );
  }
}
