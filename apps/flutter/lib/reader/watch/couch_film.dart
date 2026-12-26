import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/films.dart';
import '../../kit.dart';
import '../../ui/couch/bands.dart';
import '../../ui/couch/button.dart';
import '../../ui/couch/glass.dart';
import '../../ui/couch/resume_key.dart';
import '../../ui/couch/standing.dart';
import '../../ui/text_ruler.dart';
import '../../ui/wp_glyph.dart';
import '../front/couch/hero.dart' show TitleFit;
import '../front/couch/look.dart';
import '../front/couch/poster.dart';
import '../front/couch/unreached.dart';
import '../front/parts.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'couch_cards.dart';
import 'film_desk.dart';
import 'open.dart';
import 'picture.dart';
import 'scene_card.dart';
import 'words.dart';

class CouchFilm extends StatefulWidget {
  const CouchFilm(this.session, this.work, this.title, this.book, {super.key});
  final LibrarySession session;
  final String work, title;
  final BookAction book;

  @override
  State<CouchFilm> createState() => _CouchFilmState();
}

class _CouchFilmState extends State<CouchFilm> {
  late final desk = FilmDesk(widget.session, widget.work);
  final _scroll = ScrollController();
  int? _season;

  LibrarySession get session => widget.session;
  Films get films => session.films;

  @override
  void dispose() {
    desk.dispose();
    _scroll.dispose();
    super.dispose();
  }

  void _play(
    VideoCard card, {
    bool trailer = false,
    bool beginning = false,
    Duration? from,
  }) => unawaited(
    playFilm(
      context,
      session,
      card,
      widget.book,
      trailer: trailer,
      beginning: beginning,
      from: from,
      on: widget.work,
    ),
  );

  @override
  Widget build(BuildContext context) => ResumeKey(
    () {
      if (desk.plays case final card?) _play(card);
    },
    child: FlatGlass(
      true,
      child: Scaffold(
        backgroundColor: Colors.black,
        body: ListenableBuilder(
          listenable: desk,
          builder: (context, _) => switch ((desk.found, desk.problem)) {
            (final found?, _) => _page(context, found),
            (null, final problem?) => CouchFailure(
              session.api,
              problem,
              desk.load,
            ),
            _ => const CouchWaiting(),
          },
        ),
      ),
    ),
  );

  Widget _page(BuildContext context, VideoWork found) {
    final series = found.card.isSeries && found.seasons.isNotEmpty;
    return Stack(
      fit: StackFit.expand,
      children: [
        _Backdrop(films, found.card, _scroll),
        CouchScroll(controller: _scroll, [
          SliverToBoxAdapter(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                CouchBand(
                  child: SizedBox(
                    height: series ? 690 : 900,
                    child: Padding(
                      padding: EdgeInsets.fromLTRB(
                        CouchSize.edge,
                        0,
                        CouchSize.edge,
                        series ? 44 : 60,
                      ),
                      child: Column(
                        mainAxisAlignment: MainAxisAlignment.end,
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Flexible(child: _Told(found, lines: series ? 2 : 4)),
                          gap(26),
                          _buttons(context, found),
                        ],
                      ),
                    ),
                  ),
                ),
                if (series) ..._episodes(context, found),
                if (found.books.isNotEmpty) _books(context, found),
                if (!series && found.marks.length > 1) _scenes(context, found),
              ],
            ),
          ),
        ]),
      ],
    );
  }

  Widget _buttons(BuildContext context, VideoWork found) {
    final words = context.words, plays = desk.plays;
    return Row(
      spacing: 18,
      children: [
        if (plays != null)
          CouchButton(
            desk.playSpoken(words, plays),
            null,
            () => _play(plays),
            first: true,
            face: PlayFace(
              desk.playName(words, plays),
              share: plays.share,
              left: plays.left(words),
            ),
          ),
        if (found.trailer)
          CouchButton(
            words.watchTrailer,
            null,
            () => _play(found.card, trailer: true),
            first: plays == null,
          ),
        if (plays != null && plays.started)
          CouchButton(
            words.watchBeginning,
            Icons.replay,
            () => _play(plays, beginning: true),
            round: true,
          ),
        if (plays != null)
          Builder(
            builder: (button) => CouchButton(
              words.libraryMore,
              Icons.more_horiz,
              () => unawaited(
                showFilmMenu(button, session, plays, widget.book, page: false),
              ),
              round: true,
            ),
          ),
      ],
    );
  }

  List<Widget> _episodes(BuildContext context, VideoWork found) {
    final words = context.words;
    final at = (_season ?? desk.seasonNow(found)).clamp(
      0,
      found.seasons.length - 1,
    );
    final season = found.seasons[at], episodes = season.episodes;
    final next = episodes.indexWhere((one) => one.work == desk.plays?.work);
    return [
      if (found.seasons.length > 1)
        Padding(
          padding: const EdgeInsets.only(bottom: 26),
          child: CouchBand(
            room: 320,
            child: _Seasons(
              [for (final one in found.seasons) seasonName(words, one)],
              at,
              (next) => setState(() => _season = next),
            ),
          ),
        ),
      FilmLane(
        found.seasons.length > 1 ? null : seasonName(words, season),
        key: ValueKey(season.work),
        memory: 'episodes ${season.work}',
        count: episodes.length,
        start: next < 0 ? 0 : next,
        keeps: true,
        size: WideCard.episode,
        room: found.seasons.length > 1 ? 420 : 260,
        below: 70,
        name: (i) => filmSpoken(words, episodes[i]),
        open: (i) => _play(episodes[i]),
        hold: (cell, i) => unawaited(
          showFilmMenu(cell, session, episodes[i], widget.book, page: false),
        ),
        cell: (context, i) => episodeCard(context, films, episodes[i]),
      ),
    ];
  }

  Widget _books(BuildContext context, VideoWork found) {
    final words = context.words;
    final linked = [for (final one in found.books) desk.linked(words, one)];
    return FilmLane(
      words.watchFromBook,
      count: linked.length,
      size: BookOfFilmCard.size,
      room: 260,
      below: 70,
      name: (i) => [linked[i].book.title, ?linked[i].line].join(', '),
      open: (i) => widget.book(linked[i].book),
      cell: (context, i) => BookOfFilmCard(session, linked[i]),
    );
  }

  Widget _scenes(BuildContext context, VideoWork found) {
    final words = context.words;
    final scenes = Scenes.of(found);
    return FilmLane(
      words.watchScenes,
      count: scenes.count,
      start: scenes.here,
      keeps: true,
      size: WideCard.scene,
      below: 70,
      name: (i) => scenes.spoken(words, i),
      open: (i) => _play(found.card, from: scenes.at(i)),
      cell: (context, i) => SceneCard(films, found.card, scenes, i),
    );
  }
}

class PlayFace extends StatelessWidget {
  const PlayFace(this.name, {this.share, this.left, super.key});
  final String name;
  final double? share;
  final String? left;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 16,
      children: [
        WpGlyph(Icons.play_arrow, size: 34, color: ink),
        text(name, 30, weight: FontWeight.w600, tracking: -.3, color: ink),
        if (share case final part?)
          FilmBar(part, width: 92, height: 6, ink: ink),
        if (left case final line?)
          text(line, 27, color: ink.withValues(alpha: .7)),
      ],
    );
  }
}

class _Backdrop extends StatelessWidget {
  const _Backdrop(this.films, this.card, this.scroll);
  final Films films;
  final VideoCard card;
  final ScrollController scroll;

  static const _beside = [
    Color(0xb8000000),
    Color(0x8c000000),
    Color(0x00000000),
  ];
  static const _below = [
    Color(0xe6000000),
    Color(0x8c000000),
    Color(0x00000000),
  ];

  @override
  Widget build(BuildContext context) {
    final still = FilmPicture.wide(films, card, width: 1920);
    return Stack(
      fit: StackFit.expand,
      children: [
        ListenableBuilder(
          listenable: scroll,
          builder: (context, _) {
            final gone = scroll.hasClients
                ? (scroll.offset / 620).clamp(0.0, 1.0)
                : 0.0;
            return Stack(
              fit: StackFit.expand,
              children: [
                still,
                if (gone > 0) Opacity(opacity: gone, child: _Soft(films, card)),
              ],
            );
          },
        ),
        const DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(colors: _beside, stops: [0, .32, .68]),
          ),
        ),
        const DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.bottomCenter,
              end: Alignment.topCenter,
              colors: _below,
              stops: [0, .22, .55],
            ),
          ),
        ),
      ],
    );
  }
}

class _Soft extends StatelessWidget {
  const _Soft(this.films, this.card);
  final Films films;
  final VideoCard card;

  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      const ColoredBox(color: Colors.black),
      SoftFilm(films, card, light: .5),
    ],
  );
}

class _Told extends StatelessWidget {
  const _Told(this.found, {required this.lines});
  final VideoWork found;
  final int lines;

  @override
  Widget build(BuildContext context) {
    final words = context.words, ink = Tones.of(context).ink;
    final card = found.card;
    final ruler = TextRuler(context);
    final title = TitleFit.of(ruler, card.title, 860, wider: 1080);
    ruler.dispose();
    final facts = filmFacts(words, found).join(' · ');
    return FittedBox(
      fit: BoxFit.scaleDown,
      alignment: AlignmentDirectional.bottomStart,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 1080),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            if (found.books.isNotEmpty) ...[
              FilmBadge(words.watchBadge, 23),
              gap(10),
            ],
            title.widget(card.title),
            if (facts.isNotEmpty) ...[
              gap(12),
              text(facts, 27, weight: FontWeight.w600, tracking: -.3, lines: 1),
            ],
            if (found.summary case final about?) ...[
              gap(14),
              SizedBox(
                width: 780,
                child: text(
                  about,
                  25,
                  height: 1.36,
                  tracking: -.2,
                  color: ink.withValues(alpha: .86),
                  lines: lines,
                ),
              ),
            ],
            if (card.stopped(words) case final line?) ...[
              gap(14),
              text(
                line,
                25,
                weight: FontWeight.w600,
                tracking: -.2,
                color: ink.withValues(alpha: .9),
                lines: 1,
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class _Seasons extends StatelessWidget {
  const _Seasons(this.names, this.at, this.choose);
  final List<String> names;
  final int at;
  final ValueChanged<int> choose;

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    scrollDirection: Axis.horizontal,
    clipBehavior: Clip.none,
    padding: const EdgeInsets.symmetric(horizontal: CouchSize.edge),
    child: Row(
      spacing: 18,
      children: [
        for (final (i, name) in names.indexed)
          Semantics(
            selected: i == at,
            child: Press(
              name,
              () => choose(i),
              _SeasonFace(name, chosen: i == at),
              radius: 32,
            ),
          ),
      ],
    ),
  );
}

class _SeasonFace extends StatelessWidget {
  const _SeasonFace(this.name, {required this.chosen});
  final String name;
  final bool chosen;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink, up = Standing.of(context);
    return Container(
      constraints: const BoxConstraints(minHeight: 64),
      padding: const EdgeInsets.symmetric(horizontal: 30),
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: ink.withValues(alpha: chosen && !up ? .2 : 0),
        borderRadius: BorderRadius.circular(32),
      ),
      child: text(
        name,
        29,
        weight: FontWeight.w600,
        tracking: -.3,
        lines: 1,
        color: ink.withValues(alpha: chosen || up ? 1 : .7),
      ),
    );
  }
}

class BookOfFilmCard extends StatelessWidget {
  const BookOfFilmCard(this.session, this.linked, {super.key});
  final LibrarySession session;
  final LinkedBook linked;

  static const size = Size(760, 300);

  @override
  Widget build(BuildContext context) {
    final CatalogBook book = linked.book;
    final cover = CoverRef.of(book);
    final soft = Colors.white.withValues(alpha: .82);
    return PosterFrame(
      width: size.width,
      height: size.height,
      child: Stack(
        fit: StackFit.expand,
        children: [
          SoftCover(session, cover, light: .5, fit: BoxFit.cover),
          const ColoredBox(color: Color(0x40000000)),
          Padding(
            padding: const EdgeInsets.all(28),
            child: Row(
              spacing: 34,
              children: [
                SeatedCover(session, cover, 244, widest: 180),
                Expanded(
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(
                        book.title,
                        38,
                        weight: FontWeight.w700,
                        tracking: -.9,
                        height: 1.12,
                        lines: 2,
                      ),
                      if (book.author case final author?) ...[
                        gap(6),
                        text(author, 27, color: soft, lines: 1),
                      ],
                      if (linked.line case final line?) ...[
                        gap(22),
                        SizedBox(
                          width: 260,
                          child: PlaceLine(book.percent, height: 6),
                        ),
                        gap(10),
                        text(line, 24, color: soft, lines: 1),
                      ],
                    ],
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
