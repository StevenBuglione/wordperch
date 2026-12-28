import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/films.dart';
import '../../kit.dart';
import '../../ui/riding_title.dart';
import '../../ui/small_title.dart';
import '../../ui/spoken_turn.dart';
import '../../ui/top_row.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../front/parts.dart';
import '../front/pushed_page.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../shelves.dart';
import 'film_desk.dart';
import 'open.dart';
import 'phone_cards.dart';
import 'picture.dart';
import 'plays_on_tv.dart';
import 'scene_card.dart';
import 'words.dart';

class PhoneFilm extends StatefulWidget {
  const PhoneFilm(this.session, this.work, this.title, this.book, {super.key});
  final LibrarySession session;
  final String work, title;
  final BookAction book;

  @override
  State<PhoneFilm> createState() => _PhoneFilmState();
}

class _PhoneFilmState extends State<PhoneFilm> {
  late final desk = FilmDesk(widget.session, widget.work);
  int? _season;

  LibrarySession get session => widget.session;
  Films get films => session.films;

  static const _episode = 260.0, _scene = 190.0;

  @override
  void dispose() {
    desk.dispose();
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
  Widget build(BuildContext context) => PushedPage(
    ListenableBuilder(
      listenable: desk,
      builder: (context, _) => RidingTitles(
        child: ReachTop(
          (context, status) => Stack(
            fit: StackFit.expand,
            children: [
              SpokenTurn(
                1,
                child: switch ((desk.found, desk.problem)) {
                  (final found?, _) => _page(context, found, status),
                  (null, final problem?) => Padding(
                    padding: EdgeInsets.only(top: status + 80),
                    child: Align(
                      alignment: Alignment.topCenter,
                      child: Notice(
                        humanError(problem),
                        retry: () => unawaited(desk.load()),
                      ),
                    ),
                  ),
                  _ => const Center(
                    child: CircularProgressIndicator.adaptive(),
                  ),
                },
              ),
              Positioned(
                top: status,
                left: 16,
                right: 16,
                height: kToolbarHeight,
                child: SpokenTurn(0, child: _bar(context, status)),
              ),
            ],
          ),
        ),
      ),
    ),
  );

  Widget _bar(BuildContext context, double status) {
    final words = context.words, found = desk.found, plays = desk.plays;
    return BarRow(
      height: kToolbarHeight,
      gap: 12,
      leading: GlassSurface(
        overArtwork: true,
        child: circle(
          words.commonBack,
          Icons.arrow_back_ios_new,
          () => Navigator.pop(context),
          flat: true,
        ),
      ),
      title: ArrivingTitle(
        under: status + kToolbarHeight,
        SmallTitle(found?.card.title ?? widget.title),
      ),
      trailing: found == null || plays == null
          ? null
          : GlassSurface(
              overArtwork: true,
              child: Builder(
                builder: (anchor) => circle(
                  words.libraryMore,
                  Icons.more_horiz,
                  () => unawaited(
                    showFilmMenu(
                      anchor,
                      session,
                      plays,
                      widget.book,
                      page: false,
                      offTv: found.offTv,
                      tvWork: found.card.work,
                      changed: () => unawaited(desk.load()),
                    ),
                  ),
                  flat: true,
                ),
              ),
            ),
    );
  }

  Widget _page(BuildContext context, VideoWork found, double status) {
    final series = found.seasons.isNotEmpty;
    return ListView(
      padding: EdgeInsets.only(bottom: PhoneChrome.clearanceOf(context) + 24),
      clipBehavior: Clip.none,
      children: [
        _Top(films, found, child: _heading(context, found)),
        PlaysOnTv(
          session,
          widget.book,
          of: {
            found.card.work,
            for (final season in found.seasons)
              for (final one in season.episodes) one.work,
          },
        ),
        _about(context, found),
        gap(34),
        if (series) ...[_episodes(context, found), gap(38)],
        if (found.books.isNotEmpty) ...[
          FrontHeading(context.words.watchFromBook),
          for (final one in found.books)
            Padding(
              padding: const EdgeInsets.fromLTRB(
                UiEdge.page,
                0,
                UiEdge.page,
                12,
              ),
              child: _BookOfFilm(
                session,
                desk.linked(context.words, one),
                widget.book,
              ),
            ),
          gap(26),
        ],
        if (!series && found.marks.length > 1) _scenes(context, found),
      ],
    );
  }

  Widget _heading(BuildContext context, VideoWork found) {
    final words = context.words, plays = desk.plays;
    final facts = filmFacts(words, found).join(' · ');
    final heading = Column(
      children: [
        if (found.books.isNotEmpty) ...[
          FilmBadge(words.watchBadge, 13),
          gap(10),
        ],
        RidingTitle(
          Semantics(
            header: true,
            child: text(
              found.card.title,
              largeText(context) ? PhoneText.title.size : PhoneText.page.size,
              weight: FontWeight.w700,
              tracking: -1.3,
              height: 1.08,
              align: TextAlign.center,
            ),
          ),
        ),
        if (facts.isNotEmpty) ...[
          gap(8),
          text(
            facts,
            PhoneText.second.size,
            align: TextAlign.center,
            color: quietOnTint(context),
          ),
        ],
        gap(18),
        Wrap(
          alignment: WrapAlignment.center,
          crossAxisAlignment: WrapCrossAlignment.center,
          spacing: 12,
          runSpacing: 12,
          children: [
            if (plays != null) _PlayKey(desk, plays, () => _play(plays)),
            if (found.trailer)
              plays == null
                  ? FrontButton(
                      words.watchTrailer,
                      () => _play(found.card, trailer: true),
                      icon: Icons.play_arrow,
                    )
                  : GlassSurface(
                      child: Press(
                        words.watchTrailer,
                        () => _play(found.card, trailer: true),
                        const SizedBox.square(
                          dimension: 50,
                          child: Center(
                            child: WpGlyph(Icons.movie_outlined, size: 22),
                          ),
                        ),
                      ),
                    ),
          ],
        ),
      ],
    );
    return Semantics(container: true, explicitChildNodes: true, child: heading);
  }

  Widget _about(BuildContext context, VideoWork found) {
    final stopped = (desk.plays ?? found.card).stopped(context.words);
    if (found.summary == null && stopped == null) return const SizedBox();
    return Padding(
      padding: const EdgeInsets.fromLTRB(UiEdge.page, 22, UiEdge.page, 0),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 680),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (found.summary case final about?)
                text(about, PhoneText.body.size, height: 1.42, tracking: -.2),
              if (stopped case final line?) ...[
                gap(12),
                text(line, PhoneText.note.size, color: quiet(context)),
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _episodes(BuildContext context, VideoWork found) {
    final words = context.words;
    final at = (_season ?? desk.seasonNow(found)).clamp(
      0,
      found.seasons.length - 1,
    );
    final season = found.seasons[at], episodes = season.episodes;
    final next = episodes.indexWhere((one) => one.work == desk.plays?.work);
    final width = StillCard.roomy(context, _episode);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (found.seasons.length > 1)
          Padding(
            padding: const EdgeInsets.only(bottom: 16),
            child: SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              clipBehavior: Clip.none,
              padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
              child: Row(
                spacing: 8,
                children: [
                  for (final (i, one) in found.seasons.indexed)
                    _SeasonKey(
                      seasonName(words, one),
                      () => setState(() => _season = i),
                      chosen: i == at,
                    ),
                ],
              ),
            ),
          ),
        PhoneLane(
          key: ValueKey(season.work),
          found.seasons.length > 1 ? null : seasonName(words, season),
          width: width,
          count: episodes.length,
          start: math.max(0, next),
          cell: (context, i) => filmStill(
            context,
            films,
            episodes[i],
            width: width,
            within: true,
            open: () => _play(episodes[i]),
            hold: (cell) => unawaited(
              showFilmMenu(
                cell,
                session,
                episodes[i],
                widget.book,
                page: false,
                changed: () => unawaited(desk.load()),
              ),
            ),
          ),
        ),
      ],
    );
  }

  Widget _scenes(BuildContext context, VideoWork found) {
    final words = context.words, scenes = Scenes.of(found);
    final width = StillCard.roomy(context, _scene), below = stacksRows(context);
    return PhoneLane(
      words.watchScenes,
      width: width,
      count: scenes.count,
      start: scenes.here,
      cell: (context, i) => StillCard(
        name: scenes.spoken(words, i),
        open: () => _play(found.card, from: scenes.at(i)),
        width: width,
        title: below ? scenes.name(words, i) : null,
        note: below ? scenes.time(words, i) : null,
        child: SceneFace(
          films,
          found.card,
          scenes,
          i,
          now: false,
          number: PhoneText.page.size,
          title: PhoneText.second.size,
          note: PhoneText.note.size,
          edge: 12,
          named: !below,
        ),
      ),
    );
  }
}

class _Ground extends CustomPainter {
  const _Ground(this.canvas, this.fade);
  final Color canvas;
  final double fade;

  @override
  void paint(Canvas on, Size size) {
    final whole = Offset.zero & size, height = math.max(size.height, 1.0);
    final settled = math.min(1.0, (fade + (height - fade) * .35) / height);
    final edge = math.min(fade / height, settled);
    on.drawRect(
      whole,
      Paint()
        ..isAntiAlias = false
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            canvas.withValues(alpha: 0),
            canvas.withValues(alpha: .6),
            canvas.withValues(alpha: .92),
            canvas,
          ],
          stops: [0, edge * .55, edge, settled],
        ).createShader(whole),
    );
  }

  @override
  bool shouldRepaint(_Ground old) => old.canvas != canvas || old.fade != fade;
}

class _Top extends StatelessWidget {
  const _Top(this.films, this.found, {required this.child});
  final Films films;
  final VideoWork found;
  final Widget child;

  static const _fade = 96.0;

  @override
  Widget build(BuildContext context) {
    final canvas = Tones.of(context).canvas;
    final size = MediaQuery.sizeOf(context);
    final clear = math.min(size.width * .86, size.height * .42);
    final beside = PhoneChrome.backgroundOf(context);
    return Stack(
      clipBehavior: Clip.none,
      children: [
        Positioned(
          top: 0,
          bottom: 0,
          left: -beside.left,
          right: -beside.right,
          child: ClipRect(
            child: OverflowBox(
              alignment: Alignment.topCenter,
              minHeight: clear + _fade * 1.6,
              maxHeight: clear + _fade * 1.6,
              child: FilmPicture.wide(
                films,
                found.card,
                width: size.width * 1.6,
                at: const Alignment(.2, 0),
              ),
            ),
          ),
        ),
        Positioned(
          top: clear - _fade,
          bottom: 0,
          left: -beside.left,
          right: -beside.right,
          child: CustomPaint(painter: _Ground(canvas, _fade)),
        ),
        Padding(
          padding: EdgeInsets.fromLTRB(UiEdge.page, clear, UiEdge.page, 0),
          child: Center(heightFactor: 1, child: child),
        ),
      ],
    );
  }
}

class _PlayKey extends StatelessWidget {
  const _PlayKey(this.desk, this.card, this.run);
  final FilmDesk desk;
  final VideoCard card;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: desk.session.filmRun,
    builder: (context, running, _) => running == null
        ? _rest(context)
        : ListenableBuilder(
            listenable: running.watching,
            builder: (context, _) => running.watching.card?.work == card.work
                ? FrontButton(
                    context.words.watchOpenPlayer,
                    run,
                    icon: Icons.play_arrow,
                  )
                : _rest(context),
          ),
  );

  Widget _rest(BuildContext context) {
    final words = context.words, tones = Tones.of(context);
    final face = tones.isDark ? Colors.black : tones.canvas;
    final left = card.left(words);
    final plain = left == null || largeText(context);
    if (plain) {
      return FrontButton(
        desk.playName(words, card),
        run,
        icon: Icons.play_arrow,
      );
    }
    return Press(
      desk.playSpoken(words, card),
      run,
      Container(
        constraints: const BoxConstraints(minHeight: 50),
        padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 7),
        decoration: BoxDecoration(
          color: tones.ink,
          borderRadius: BorderRadius.circular(UiCorner.floating),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 8,
          children: [
            WpGlyph(Icons.play_arrow, size: 20, color: face),
            Flexible(
              child: text(
                desk.playName(words, card),
                PhoneText.body.size,
                weight: FontWeight.w600,
                tracking: -.3,
                color: face,
                lines: 1,
              ),
            ),
            if (card.share case final part?)
              FilmBar(part, width: 32, ink: face),
            text(
              left,
              PhoneText.note.size,
              color: face.withValues(alpha: .74),
              lines: 1,
            ),
          ],
        ),
      ),
      radius: UiCorner.floating,
      grow: false,
    );
  }
}

class _SeasonKey extends StatelessWidget {
  const _SeasonKey(this.name, this.run, {required this.chosen});
  final String name;
  final VoidCallback run;
  final bool chosen;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Semantics(
      selected: chosen,
      child: Press(
        name,
        run,
        Container(
          constraints: const BoxConstraints(minHeight: 44),
          padding: const EdgeInsets.symmetric(horizontal: 16),
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: chosen ? tones.ink : tabFill(tones),
            borderRadius: BorderRadius.circular(UiCorner.floating),
          ),
          child: text(
            name,
            PhoneText.second.size,
            weight: FontWeight.w600,
            color: chosen
                ? tones.isDark
                      ? Colors.black
                      : tones.canvas
                : tones.ink,
            lines: 1,
          ),
        ),
        radius: UiCorner.floating,
        grow: false,
      ),
    );
  }
}

class _BookOfFilm extends StatelessWidget {
  const _BookOfFilm(this.session, this.linked, this.open);
  final LibrarySession session;
  final LinkedBook linked;
  final BookAction open;

  @override
  Widget build(BuildContext context) {
    final book = linked.book;
    return FrontPanel(
      [book.title, ?book.author, ?linked.line].join(', '),
      () => open(book),
      child: BesideOrBelow(
        SeatedCover(session, CoverRef.of(book), 120, widest: 90),
        gap: 18,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(
              book.title,
              PhoneText.body.size,
              weight: FontWeight.w600,
              tracking: -.3,
              lines: 3,
            ),
            if (book.author case final author?) ...[
              gap(2),
              text(author, PhoneText.second.size, color: quiet(context)),
            ],
            if (linked.line case final line?) ...[
              gap(14),
              PlaceLine(book.percent, height: 4),
              gap(7),
              text(line, PhoneText.note.size, color: quiet(context)),
            ],
          ],
        ),
      ),
    );
  }
}
