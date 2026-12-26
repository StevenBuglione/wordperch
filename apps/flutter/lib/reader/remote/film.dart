import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../data/remote.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/phone_transport.dart';
import '../../ui/symbol_view.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../watch/about_film.dart';
import '../watch/film_screen.dart' show trackNames;
import '../watch/picture.dart';
import '../watch/round_key.dart';
import '../watch/scene_card.dart';
import '../watch/seek_line.dart';
import '../watch/words.dart';
import 'desk.dart';

class RemoteFilmLight extends StatelessWidget {
  const RemoteFilmLight(this.session, this.film, this.child, {super.key});
  final LibrarySession session;
  final RemoteFilmNow film;
  final Widget child;

  @override
  Widget build(BuildContext context) => ToneScope(
    Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.dark,
    child: Stack(
      fit: StackFit.expand,
      children: [
        const ColoredBox(color: Colors.black),
        AboutFilm(session.films, film.work, (context, found) {
          final card = found?.card;
          return card == null
              ? const SizedBox.expand()
              : SoftFilm(session.films, card, light: .3);
        }),
        child,
      ],
    ),
  );
}

class RemoteFilm extends StatefulWidget {
  const RemoteFilm(
    this.session,
    this.desk,
    this.now,
    this.film, {
    required this.here,
    super.key,
  });
  final LibrarySession session;
  final RemoteDesk desk;
  final RemoteNow now;
  final RemoteFilmNow film;
  final VoidCallback here;

  @override
  State<RemoteFilm> createState() => _RemoteFilmState();
}

class _RemoteFilmState extends State<RemoteFilm> {
  final _since = Stopwatch()..start();
  late final Timer _beat = Timer.periodic(const Duration(milliseconds: 500), (
    _,
  ) {
    if (mounted && widget.now.playing) setState(() {});
  });
  late String _told = _said(widget);

  static String _said(RemoteFilm one) => '${one.now.playing} ${one.film.data}';

  RemoteFilmNow get film => widget.film;
  RemoteDesk get desk => widget.desk;

  @override
  void initState() {
    super.initState();
    _beat.isActive;
  }

  @override
  void didUpdateWidget(RemoteFilm old) {
    super.didUpdateWidget(old);
    final next = _said(widget);
    if (next == _told) return;
    _told = next;
    _since.reset();
  }

  @override
  void dispose() {
    _beat.cancel();
    super.dispose();
  }

  Duration get _at {
    final at = film.at + (widget.now.playing ? _since.elapsed : Duration.zero);
    final whole = film.length;
    return whole != null && at > whole ? whole : at;
  }

  Map<String, Object?> _then(Duration at) {
    final whole = film.length;
    final kept = at.isNegative
        ? Duration.zero
        : whole != null && at > whole
        ? whole
        : at;
    return {
      'film': {...film.data, 'positionMs': kept.inMilliseconds},
    };
  }

  void _step(int by) {
    Haptics.press();
    unawaited(
      desk.send(
        by < 0 ? 'back' : 'forward',
        expect: _then(_at + const Duration(seconds: 10) * by),
      ),
    );
  }

  void _toggle() {
    Haptics.press();
    final playing = widget.now.playing;
    unawaited(
      desk.send(
        playing ? 'pause' : 'play',
        expect: {'playing': !playing, ..._then(_at)},
      ),
    );
  }

  void _go(Duration to) {
    Haptics.set();
    unawaited(desk.send('seek:${to.inSeconds}', expect: _then(to)));
  }

  Future<void> _choose(BuildContext anchor, {required bool sound}) async {
    final words = anchor.words;
    final tracks = sound ? film.sounds : film.subtitles;
    final names = trackNames(words, tracks);
    final now = sound ? film.sound : film.subtitle ?? 'off';
    final icon = sound ? Icons.volume_up_outlined : Icons.subtitles_outlined;
    GlassMenuItem<String> item(String id, String name) =>
        GlassMenuItem(id, name, icon, checked: id == now);
    final chosen = await showGlassMenu<String>(
      anchor,
      dismiss: words.commonClose,
      heading: sound ? words.watchSound : words.watchSubtitles,
      items: [
        if (!sound) item('off', words.watchSubtitlesOff),
        for (final (i, one) in tracks.indexed) item(one.id, names[i]),
      ],
    );
    if (chosen == null || !mounted) return;
    Haptics.set();
    unawaited(desk.send('${sound ? 'sound' : 'subtitles'}:$chosen'));
  }

  @override
  Widget build(BuildContext context) => AboutFilm(
    widget.session.films,
    film.work,
    (context, found) => LayoutBuilder(
      builder: (context, box) {
        final wide = box.maxHeight < 420 && box.maxWidth > 530;
        final picture = _picture(found?.card, wide ? box.maxHeight * .5 : null);
        final below = Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            _titles(context, found),
            gap(12),
            SeekLine(_at, film.length, widget.now.can('seek') ? _go : null),
            gap(wide ? 6 : 22),
            Center(child: _transport(context)),
            gap(wide ? 14 : 40),
            _foot(context),
          ],
        );
        return SingleChildScrollView(
          padding: const EdgeInsets.symmetric(horizontal: 24),
          child: ConstrainedBox(
            constraints: BoxConstraints(maxWidth: wide ? 860 : 455),
            child: wide
                ? Row(
                    spacing: 32,
                    children: [
                      Expanded(flex: 4, child: picture),
                      Expanded(flex: 5, child: below),
                    ],
                  )
                : Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [picture, gap(30), below],
                  ),
          ),
        );
      },
    ),
  );

  Widget _picture(VideoCard? card, double? most) => ConstrainedBox(
    constraints: BoxConstraints(maxHeight: most ?? double.infinity),
    child: AspectRatio(
      aspectRatio: 16 / 9,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(16),
        child: ColoredBox(
          color: const Color(0x33ffffff),
          child: card == null
              ? const SizedBox.expand()
              : FilmPicture.wide(widget.session.films, card, width: 420),
        ),
      ),
    ),
  );

  Widget _titles(BuildContext context, VideoWork? found) {
    final words = context.words, within = found?.card.within;
    final genre = found?.genres.firstOrNull;
    final line = [
      if (film.trailer)
        words.watchTrailer
      else if (film.series != null) ...[
        ?within?.short(words),
        film.title,
      ] else ...[
        if (found?.card.year case final year?) '$year',
        ?genre,
      ],
    ].join(' · ');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          film.series ?? film.title,
          26,
          weight: FontWeight.w700,
          tracking: -.7,
          lines: 2,
        ),
        if (line.isNotEmpty) ...[
          gap(2),
          text(line, 16, color: const Color(0xb3ffffff), lines: 2),
        ],
      ],
    );
  }

  Widget _transport(BuildContext context) {
    final words = context.words, playing = widget.now.playing;
    final steps = widget.now.can('back');
    const big = 82.0;
    Widget step(String name, WpSymbol symbol, int by) => RoundKey(
      name,
      null,
      () => _step(by),
      symbol: symbol,
      side: big * .74,
      mark: big * .4,
    );
    return Row(
      mainAxisSize: MainAxisSize.min,
      spacing: big * .5,
      children: [
        if (steps) step(words.watchBackTen, WpSymbol.back10, -1),
        GlassSurface(
          overArtwork: true,
          child: SizedBox.square(
            dimension: big,
            child: Center(
              child: PhoneTransport(
                playing ? words.readerPlaybackPause : words.settingsPlay,
                playing ? TransportMark.pause : TransportMark.play,
                _toggle,
                size: big * .46,
              ),
            ),
          ),
        ),
        if (steps) step(words.watchForwardTen, WpSymbol.ahead10, 1),
      ],
    );
  }

  Widget _foot(BuildContext context) {
    final words = context.words, chooses = widget.now.can('tracks');
    Widget key(String name, IconData icon, {required bool sound}) => Builder(
      builder: (anchor) => RoundKey(
        name,
        icon,
        () => unawaited(_choose(anchor, sound: sound)),
        side: 50,
      ),
    );
    const room = SizedBox.square(dimension: 50);
    return Row(
      mainAxisAlignment: MainAxisAlignment.spaceBetween,
      spacing: 12,
      children: [
        if (chooses && film.subtitles.isNotEmpty)
          key(words.watchSubtitles, Icons.subtitles_outlined, sound: false)
        else
          room,
        Flexible(child: WatchHere(widget.here, waits: desk.leaving)),
        if (chooses && film.sounds.length > 1)
          key(words.watchSound, Icons.volume_up_outlined, sound: true)
        else
          room,
      ],
    );
  }
}

class WatchHere extends StatelessWidget {
  const WatchHere(this.run, {this.waits = false, super.key});
  final VoidCallback run;
  final bool waits;

  @override
  Widget build(BuildContext context) => GlassSurface(
    overArtwork: true,
    child: Press(
      context.words.watchHere,
      waits ? () {} : run,
      ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 50),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 10),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: 9,
            children: [
              const WpGlyph(Icons.phone_iphone, size: 20, color: Colors.white),
              Flexible(
                child: text(
                  context.words.watchHere,
                  17,
                  weight: FontWeight.w600,
                  color: Colors.white.withValues(alpha: waits ? .5 : 1),
                  lines: 2,
                ),
              ),
            ],
          ),
        ),
      ),
      radius: 25,
      feel: true,
    ),
  );
}
