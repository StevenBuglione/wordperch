import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/top_row.dart';
import '../components.dart';
import '../front/parts.dart';
import '../front/pushed_page.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../shelves.dart';
import 'film_feed.dart';
import 'history_page.dart';
import 'open.dart';
import 'phone_cards.dart';
import 'words.dart';

class PhoneFilmShelf extends StatefulWidget {
  const PhoneFilmShelf(this.session, this.book, {super.key});
  final LibrarySession session;
  final BookAction book;

  @override
  State<PhoneFilmShelf> createState() => _PhoneFilmShelfState();
}

class _PhoneFilmShelfState extends State<PhoneFilmShelf> {
  late final _feed = FilmFeed(widget.session.films);

  static const _space = 14.0;

  @override
  void dispose() {
    _feed.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => PushedPage(
    ReachTop(
      heading: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: TopRow(
          filmsTitle(context.words, widget.session.films),
          leading: GlassSurface(
            child: circle(
              context.words.commonBack,
              Icons.arrow_back_ios_new,
              () => Navigator.pop(context),
              flat: true,
            ),
          ),
          trailing: GlassSurface(
            child: circle(
              context.words.watchHistory,
              Icons.history,
              () => unawaited(
                showFilmHistory(context, widget.session, widget.book),
              ),
              flat: true,
            ),
          ),
        ),
      ),
      (context, status) => ListenableBuilder(
        listenable: _feed,
        builder: (context, _) => _content(context, status),
      ),
    ),
  );

  Widget _content(BuildContext context, double status) {
    final problem = _feed.problem;
    if (_feed.empty) {
      return Padding(
        padding: EdgeInsets.only(top: status + 24),
        child: Align(
          alignment: Alignment.topCenter,
          child: problem != null
              ? Notice(humanError(problem), retry: _feed.retry)
              : _feed.waiting
              ? const CircularProgressIndicator.adaptive()
              : text(
                  context.words.watchEmpty,
                  PhoneText.body.size,
                  color: quiet(context),
                ),
        ),
      );
    }
    final room = pageRoom(context);
    final across = (room / 150).floor().clamp(largeText(context) ? 2 : 3, 8);
    final width = (room - _space * (across - 1)) / across;
    return GridView.builder(
      clipBehavior: Clip.none,
      padding: EdgeInsets.fromLTRB(
        UiEdge.page,
        status + 10,
        UiEdge.page,
        PhoneChrome.clearanceOf(context) + 24,
      ),
      gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
        crossAxisCount: across,
        crossAxisSpacing: _space,
        mainAxisSpacing: _space + 4,
        mainAxisExtent: width * 1.5,
      ),
      itemCount: _feed.count,
      findChildIndexCallback: _feed.placeOf,
      itemBuilder: (context, i) {
        _feed.reached(i);
        final card = _feed.at(i), session = widget.session;
        return PhonePoster(
          key: ValueKey(card.work),
          session.films,
          card,
          width,
          open: () => unawaited(openFilm(context, session, card, widget.book)),
          hold: (cell) =>
              unawaited(showFilmMenu(cell, session, card, widget.book)),
        );
      },
    );
  }
}
