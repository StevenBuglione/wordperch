import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../data/remote.dart';
import '../../data/watching.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/glass_menu.dart';
import '../../ui/hand_speed.dart';
import '../../ui/haptics.dart';
import '../../ui/phone_transport.dart';
import '../../ui/symbol_view.dart';
import '../../ui/system_ink.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../live/clear.dart' show Measured;
import 'film_face.dart';
import 'film_route.dart';
import 'film_run.dart';
import 'film_screen.dart';
import 'film_seat.dart';
import 'film_stage.dart';
import 'next_card.dart';
import 'picture.dart';
import 'play_on_tv.dart';
import 'round_key.dart';
import 'seek_line.dart';
import 'track_names.dart';
import 'words.dart';

class PhonePlayer extends StatefulWidget {
  const PhonePlayer(
    this.session,
    this.card,
    this.run, {
    this.trailer = false,
    this.beginning = false,
    this.rests = false,
    this.runs = false,
    this.from,
    super.key,
  });
  final LibrarySession session;
  final VideoCard card;
  final FilmRun run;
  final bool trailer, beginning, rests, runs;
  final Duration? from;

  @override
  State<PhonePlayer> createState() => _PhonePlayerState();
}

class _PhonePlayerState extends State<PhonePlayer> {
  Watching get watching => widget.run.watching;
  final _node = FocusNode(debugLabel: 'the film');
  bool _shown = true;
  Timer? _rest;
  bool _held = false, _minimized = false;
  final _footHeight = ValueNotifier<double>(0);

  static const _patience = Duration(seconds: 4);
  static const _soft = Color(0xccffffff);

  @override
  void initState() {
    super.initState();
    watching.addListener(_changed);
    if (!widget.runs) {
      widget.run.start(
        widget.card,
        trailer: widget.trailer,
        beginning: widget.beginning,
        rests: widget.rests,
        from: widget.from,
      );
    }
    _wait();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    widget.run.speak(context.words);
  }

  @override
  void dispose() {
    _rest?.cancel();
    watching.removeListener(_changed);
    if (!_minimized) unawaited(widget.run.close());
    _node.dispose();
    _footHeight.dispose();
    super.dispose();
  }

  void _changed() {
    if (!mounted) return;
    if (watching.over && watching.next == null) return _leave();
    if (!watching.playing && !_shown) setState(() => _shown = true);
    if (watching.playing && !(_rest?.isActive ?? false)) _wait();
  }

  void _wait() {
    _rest?.cancel();
    _rest = Timer(_patience, () {
      if (!mounted || !_shown || !watching.playing) return;
      if (_held ||
          ModalRoute.of(context)?.isCurrent != true ||
          MediaQuery.accessibleNavigationOf(context)) {
        return _wait();
      }
      setState(() => _shown = false);
    });
  }

  void _leave() {
    if (ModalRoute.of(context)?.isCurrent ?? false) Navigator.pop(context);
  }

  Future<void> _onTv(RemoteNow tv) async {
    final card = watching.card ?? widget.card;
    await watching.pause();
    if (!mounted) return;
    final went = await playOnTv(context, widget.session, tv, card);
    if (went && mounted) _leave();
  }

  void _pull(DragStartDetails _) {
    if (!widget.run.minimizes) return;
    FilmRoute.of(
      context,
    )?.pull(FilmStage.travel(context, FilmFace.shapeOf(watching.player)));
  }

  void _pulled([DragEndDetails? drag]) {
    final route = FilmRoute.of(context);
    if (route == null || !route.pulled) return;
    if (route.release(drag?.primaryVelocity ?? 0)) _minimize();
  }

  void _minimize() {
    final route = FilmRoute.of(context);
    if (route == null || !route.isCurrent || !widget.run.minimizes) return;
    Haptics.press();
    _minimized = true;
    final screen = MediaQuery.sizeOf(context);
    widget.run.minimize(
      upright:
          !kIsWeb && screen.width > screen.height && screen.shortestSide < 500,
    );
    route.drop();
  }

  void _tap() {
    if (_shown && MediaQuery.accessibleNavigationOf(context)) return;
    setState(() => _shown = !_shown);
    if (_shown) _wait();
  }

  void _does(Future<void> Function() run) {
    Haptics.press();
    unawaited(run());
    _wait();
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    switch (event.logicalKey) {
      case LogicalKeyboardKey.escape:
        _leave();
      case LogicalKeyboardKey.space || LogicalKeyboardKey.mediaPlayPause:
        if (event is KeyDownEvent) _does(widget.run.toggle);
      case LogicalKeyboardKey.arrowLeft:
        _does(() => watching.step(-1));
      case LogicalKeyboardKey.arrowRight:
        _does(() => watching.step(1));
      default:
        return KeyEventResult.ignored;
    }
    setState(() => _shown = true);
    return KeyEventResult.handled;
  }

  @override
  Widget build(BuildContext context) => AnnotatedRegion<SystemUiOverlayStyle>(
    value: SystemInk.of(Brightness.light),
    child: ToneScope(
      Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.dark,
      child: Scaffold(
        backgroundColor: Colors.transparent,
        body: Focus(
          focusNode: _node,
          autofocus: true,
          onKeyEvent: _key,
          child: ListenableBuilder(
            listenable: watching,
            builder: (context, _) => HandDetector(
              excludeFromSemantics: true,
              onVerticalDragStart: _pull,
              onVerticalDragUpdate: (drag) =>
                  FilmRoute.of(context)?.drag(drag.delta.dy),
              onVerticalDragEnd: _pulled,
              onVerticalDragCancel: _pulled,
              child: FilmStage(
                shape: FilmFace.shapeOf(watching.player),
                picture: FilmFace.stage(watching.player, widget.run.hands),
                still: FilmPicture.wide(
                  widget.session.films,
                  watching.card ?? widget.card,
                  width: FilmFrame.drawn,
                ),
                touch: GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: _tap,
                ),
                over: _over(context),
              ),
            ),
          ),
        ),
      ),
    ),
  );

  List<Widget> _over(BuildContext context) {
    final state = watching.state, next = watching.next;
    final edge = MediaQuery.paddingOf(context);
    final size = MediaQuery.sizeOf(context);
    final wide = size.width > size.height;
    final side = wide ? edge.left + 20 : 16.0;
    final top = edge.top + (wide ? 14 : 4);
    final right = wide ? edge.right + 20 : 16.0;
    Widget head({bool sends = false}) => Positioned(
      top: top,
      left: side,
      right: right,
      child: GlassGroup(
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 10,
          children: [
            if (!widget.trailer && FilmRoute.of(context) != null)
              RoundKey(
                context.words.watchMinimize,
                Icons.keyboard_arrow_down,
                _minimize,
              ),
            RoundKey(context.words.commonClose, Icons.close, _leave),
            if (sends) ...[const Spacer(), PlayOnTvKey(widget.session, _onTv)],
          ],
        ),
      ),
    );
    if (state == FilmState.failed) {
      return [
        FilmStops(
          watching.trouble,
          17,
          file: watching.file,
          again: FrontButton(
            context.words.commonTryAgain,
            () => _does(watching.again),
          ),
        ),
        head(),
      ];
    }
    if (watching.over && next != null) {
      return [
        const IgnorePointer(
          child: BesideGlass(ColoredBox(color: Color(0xb3000000))),
        ),
        Center(
          child: SingleChildScrollView(
            padding: EdgeInsets.fromLTRB(24, top + 60, 24, edge.bottom + 24),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 460),
              child: NextCard(
                watching,
                next,
                small: true,
                child: FrontButton(
                  watching.asks
                      ? context.words.watchKeepGoing
                      : context.words.watchPlayNow,
                  () => _does(watching.playNext),
                  icon: Icons.play_arrow,
                ),
              ),
            ),
          ),
        ),
        head(),
      ];
    }
    final low = edge.bottom + (wide ? 10.0 : 22.0);
    return [
      if (state == FilmState.opening || state == FilmState.waiting)
        const IgnorePointer(child: BesideGlass(FilmWaits(44))),
      IgnorePointer(
        ignoring: !_shown,
        child: ExcludeSemantics(
          excluding: !_shown,
          child: FadedGlass.towards(
            _shown ? 1 : 0,
            duration: motion(context, 220),
            child: Stack(
              fit: StackFit.expand,
              children: [
                const IgnorePointer(
                  child: BesideGlass(ColoredBox(color: Color(0x66000000))),
                ),
                Center(
                  child: GlassGroup(child: _transport(context, state, wide)),
                ),
                head(sends: !watching.trailer),
                Positioned(
                  left: side,
                  right: right,
                  bottom: low,
                  child: Measured(_footHeight, child: _foot(context)),
                ),
              ],
            ),
          ),
        ),
      ),
      if (watching.player.line case final line?)
        ValueListenableBuilder(
          valueListenable: _footHeight,
          builder: (context, height, child) => AnimatedPositioned(
            duration: motion(context, 220),
            left: side + 8,
            right: side + 8,
            bottom: low + (_shown ? height + 14 : 8),
            child: child!,
          ),
          child: IgnorePointer(
            child: BesideGlass(Center(child: FilmLine(line, wide ? 22 : 19))),
          ),
        ),
    ];
  }

  Widget _transport(BuildContext context, FilmState state, bool wide) {
    final words = context.words;
    final big = wide ? 80.0 : 74.0;
    final playing = state == FilmState.playing || state == FilmState.waiting;
    Widget step(String name, WpSymbol symbol, int by) => RoundKey(
      name,
      null,
      () => _does(() => watching.step(by)),
      symbol: symbol,
      side: big * .76,
      mark: big * .42,
    );
    return Row(
      mainAxisSize: MainAxisSize.min,
      spacing: big * .44,
      children: [
        if (!watching.trailer) step(words.watchBackTen, WpSymbol.back10, -1),
        GlassSurface(
          overArtwork: true,
          child: SizedBox.square(
            dimension: big,
            child: Center(
              child: PhoneTransport(
                playing ? words.readerPlaybackPause : words.settingsPlay,
                playing ? TransportMark.pause : TransportMark.play,
                () => _does(widget.run.toggle),
                size: big * .46,
              ),
            ),
          ),
        ),
        if (!watching.trailer) step(words.watchForwardTen, WpSymbol.ahead10, 1),
      ],
    );
  }

  Widget _foot(BuildContext context) {
    final words = context.words, card = watching.card ?? widget.card;
    final sounds = watching.player.sounds;
    final subtitles = watching.player.subtitles;
    final genre = watching.about?.genres.firstOrNull;
    final within = card.within;
    final lead = within == null
        ? [if (card.year case final year?) '$year', ?genre]
        : [?within.short(words), card.title];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          spacing: 10,
          children: [
            Expanded(
              child: BesideGlass(
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    if (watching.trailer)
                      text(words.watchTrailer, 13, color: _soft, lines: 1)
                    else if (lead.isNotEmpty)
                      text(lead.join(' · '), 13, color: _soft, lines: 1),
                    text(
                      filmName(words, card),
                      23,
                      weight: FontWeight.w700,
                      tracking: -.6,
                      lines: 2,
                    ),
                    if (watching.silent)
                      Semantics(
                        liveRegion: true,
                        child: text(
                          filmSilent(words, watching.file),
                          PhoneText.second.size,
                          color: _soft,
                        ),
                      ),
                  ],
                ),
              ),
            ),
            if (subtitles.isNotEmpty || sounds.length > 1)
              GlassGroup(
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  spacing: 10,
                  children: [
                    if (subtitles.isNotEmpty)
                      Builder(
                        builder: (anchor) => RoundKey(
                          words.watchSubtitles,
                          Icons.subtitles_outlined,
                          () => unawaited(_subtitles(anchor)),
                        ),
                      ),
                    if (sounds.length > 1)
                      Builder(
                        builder: (anchor) => RoundKey(
                          words.watchSound,
                          Icons.volume_up_outlined,
                          () => unawaited(_sound(anchor)),
                        ),
                      ),
                  ],
                ),
              ),
          ],
        ),
        gap(8),
        BesideGlass(
          SeekLine(
            watching.at,
            watching.length,
            (to) => _does(() => watching.goTo(to)),
            holds: (held) => _held = held,
          ),
        ),
      ],
    );
  }

  Future<void> _sound(BuildContext anchor) async {
    final player = watching.player;
    final chosen = await _choose(
      anchor,
      anchor.words.watchSound,
      Icons.volume_up_outlined,
      player.sounds,
      player.sound,
    );
    if (chosen != null) await player.chooseSound(chosen);
  }

  Future<void> _subtitles(BuildContext anchor) async {
    final player = watching.player;
    final chosen = await _choose(
      anchor,
      anchor.words.watchSubtitles,
      Icons.subtitles_outlined,
      player.subtitles,
      player.subtitle,
      off: anchor.words.watchSubtitlesOff,
    );
    if (chosen != null) {
      await player.chooseSubtitles(chosen.isEmpty ? null : chosen);
    }
  }

  Future<String?> _choose(
    BuildContext anchor,
    String heading,
    IconData icon,
    List<FilmTrack> tracks,
    String? now, {
    String? off,
  }) {
    final names = trackNames(anchor.words, tracks);
    return showGlassMenu<String>(
      anchor,
      dismiss: anchor.words.commonClose,
      heading: heading,
      items: [
        if (off != null) GlassMenuItem('', off, icon, checked: now == null),
        for (final (i, one) in tracks.indexed)
          GlassMenuItem(one.id, names[i], icon, checked: one.id == now),
      ],
    );
  }
}
