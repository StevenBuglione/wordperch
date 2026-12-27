import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/remote.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../remote/desk.dart';
import '../remote_screen.dart';
import '../shelves.dart';
import 'about_film.dart';
import 'open.dart';
import 'picture.dart';

class PlaysOnTv extends StatelessWidget {
  const PlaysOnTv(
    this.session,
    this.book, {
    this.of,
    this.edges = const EdgeInsets.fromLTRB(UiEdge.page, 28, UiEdge.page, 0),
    super.key,
  });
  final LibrarySession session;
  final BookAction book;
  final Set<String>? of;
  final EdgeInsets edges;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session.tvs,
    builder: (context, _) => Column(
      children: [
        for (final tv in session.tvs.on)
          if (tv.film case final film? when of?.contains(film.work) ?? true)
            Padding(
              padding: edges,
              child: _Row(session, tv, film, book, key: ValueKey(tv.id)),
            ),
      ],
    ),
  );
}

class _Row extends StatefulWidget {
  const _Row(this.session, this.tv, this.film, this.book, {super.key});
  final LibrarySession session;
  final RemoteNow tv;
  final RemoteFilmNow film;
  final BookAction book;

  @override
  State<_Row> createState() => _RowState();
}

class _RowState extends State<_Row> {
  bool _taking = false;

  LibrarySession get session => widget.session;
  RemoteNow get tv => widget.tv;

  Future<void> _here() async {
    if (_taking) return;
    setState(() => _taking = true);
    Haptics.open();
    final desk = RemoteDesk(session, tv.id, page: false);
    try {
      final film = await desk.leaveFilm();
      if (film != null && mounted) {
        await watchHere(context, session, film, widget.book);
      }
    } finally {
      desk.dispose();
      if (mounted) setState(() => _taking = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words, tones = Tones.of(context);
    final on = tv.playing
        ? words.watchPlayingOn(tv.name)
        : words.homePausedOn(tv.name);
    final title = widget.film.series ?? widget.film.title;
    final open = Press(
      '$on. $title. ${words.remoteOpen}',
      () => showRemote(context, session, tv.id, tv.name),
      Row(
        spacing: 13,
        children: [
          ClipRRect(
            borderRadius: BorderRadius.circular(8),
            child: SizedBox(
              width: 92,
              height: 52,
              child: AboutFilm(
                session.films,
                widget.film.work,
                (context, found) => ColoredBox(
                  color: tones.ink.withValues(alpha: .1),
                  child: found == null
                      ? const SizedBox.expand()
                      : FilmPicture.wide(session.films, found.card, width: 92),
                ),
              ),
            ),
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(on, 14, color: tones.secondary, lines: 2),
                gap(2),
                text(title, 17, weight: FontWeight.w600, lines: 2),
              ],
            ),
          ),
        ],
      ),
      radius: UiCorner.card,
      grow: false,
      feel: true,
    );
    final here = Press(
      words.watchHere,
      () => unawaited(_here()),
      Container(
        constraints: const BoxConstraints(minHeight: 44),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
        decoration: BoxDecoration(
          color: tones.ink.withValues(alpha: .12),
          borderRadius: BorderRadius.circular(22),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: 7,
          children: [
            WpGlyph(Icons.phone_iphone, size: 17, color: tones.ink),
            Flexible(
              child: text(
                words.watchHere,
                15,
                weight: FontWeight.w600,
                lines: 2,
                color: tones.ink.withValues(alpha: _taking ? .5 : 1),
              ),
            ),
          ],
        ),
      ),
      radius: 22,
      feel: true,
    );
    return DecoratedBox(
      decoration: pane(fill: tones.surface(context), radius: UiCorner.card),
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 12,
          children: [open, here],
        ),
      ),
    );
  }
}
