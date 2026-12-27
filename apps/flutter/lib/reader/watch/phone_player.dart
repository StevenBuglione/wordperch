import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../data/remote.dart';
import '../../data/watching.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/phone_transport.dart';
import '../../ui/symbol_view.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../live/clear.dart' show Measured;
import 'film_on_tv.dart';
import 'film_outside.dart';
import 'film_screen.dart';
import 'next_card.dart';
import 'play_on_tv.dart';
import 'round_key.dart';
import 'seek_line.dart';
import 'track_names.dart';
import 'words.dart';

class PhonePlayer extends StatefulWidget {
  const PhonePlayer(
    this.session,
    this.card,
    this.watching, {
    this.trailer = false,
    this.beginning = false,
    this.from,
    super.key,
  });
  final LibrarySession session;
  final VideoCard card;
  final Watching watching;
  final bool trailer, beginning;
  final Duration? from;

  @override
  State<PhonePlayer> createState() => _PhonePlayerState();
}

class _PhonePlayerState extends State<PhonePlayer> with WidgetsBindingObserver {
  Watching get watching => widget.watching;
  final _node = FocusNode(debugLabel: 'the film');
  late final _outside = FilmOutside(
    FilmOnTv(watching, resume: () => unawaited(watching.resume())),
    widget.session.films,
    widget.session.sounding,
  );
  bool _shown = true, _away = false;
  Timer? _rest;
  bool _held = false;
  final _footHeight = ValueNotifier<double>(0);

  static const _patience = Duration(seconds: 4);
  static const _soft = Color(0xccffffff);

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    widget.session.sounding
      ..hush()
      ..addListener(_yield);
    watching.addListener(_changed);
    unawaited(
      watching.start(
        widget.card,
        trailer: widget.trailer,
        beginning: widget.beginning,
        at: widget.from,
      ),
    );
    _wait();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _outside.speak(context.words);
  }

  @override
  void dispose() {
    _outside.dispose();
    widget.session.sounding.removeListener(_yield);
    WidgetsBinding.instance.removeObserver(this);
    _rest?.cancel();
    watching
      ..removeListener(_changed)
      ..dispose();
    _node.dispose();
    _footHeight.dispose();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    switch (state) {
      case AppLifecycleState.resumed:
        _away = false;
      case AppLifecycleState.hidden || AppLifecycleState.paused:
        if (_away) return;
        _away = true;
        unawaited(watching.pause());
      case AppLifecycleState.inactive || AppLifecycleState.detached:
        return;
    }
  }

  void _yield() {
    if (widget.session.sounding.on) unawaited(watching.pause());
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
        if (event is KeyDownEvent) _does(watching.toggle);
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
    value: SystemUiOverlayStyle.light,
    child: ToneScope(
      Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.dark,
      child: Scaffold(
        backgroundColor: Colors.black,
        body: Focus(
          focusNode: _node,
          autofocus: true,
          onKeyEvent: _key,
          child: ListenableBuilder(
            listenable: watching,
            builder: (context, _) => Stack(
              fit: StackFit.expand,
              children: [
                GestureDetector(
                  behavior: HitTestBehavior.opaque,
                  onTap: _tap,
                  child: FilmScreen(watching.player),
                ),
                ..._over(context),
              ],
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
    final close = Positioned(
      top: top,
      left: side,
      child: RoundKey(context.words.commonClose, Icons.close, _leave),
    );
    if (state == FilmState.failed) {
      return [
        FilmStops(
          watching.trouble,
          17,
          again: FrontButton(
            context.words.commonTryAgain,
            () => _does(watching.again),
          ),
        ),
        close,
      ];
    }
    if (watching.over && next != null) {
      return [
        const IgnorePointer(child: ColoredBox(color: Color(0xb3000000))),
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
        close,
      ];
    }
    final low = edge.bottom + (wide ? 10.0 : 22.0);
    return [
      if (state == FilmState.opening || state == FilmState.waiting)
        const IgnorePointer(child: FilmWaits(44)),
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
                Center(child: _transport(context, state, wide)),
                close,
                if (!watching.trailer)
                  Positioned(
                    top: top,
                    right: wide ? edge.right + 20 : 16,
                    child: PlayOnTvKey(widget.session, _onTv),
                  ),
                Positioned(
                  left: side,
                  right: wide ? edge.right + 20 : 16,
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
            child: Center(child: FilmLine(line, wide ? 22 : 19)),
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
                () => _does(watching.toggle),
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
                  ],
                ),
              ),
            ),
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
