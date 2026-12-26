import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../data/watching.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/glass_menu.dart';
import '../../ui/haptics.dart';
import '../../ui/phone_transport.dart';
import '../../ui/reader_slider.dart';
import '../../ui/symbol_view.dart';
import '../../ui/wp_glyph.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'film_screen.dart';
import 'next_card.dart';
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
  bool _shown = true;
  Timer? _rest;
  double? _drag;

  static const _patience = Duration(seconds: 4);
  static const _soft = Color(0xccffffff);

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    widget.session.sounding.hush();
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
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _rest?.cancel();
    watching
      ..removeListener(_changed)
      ..dispose();
    _node.dispose();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.paused ||
        state == AppLifecycleState.hidden) {
      unawaited(watching.pause());
    }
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
      if (_drag != null ||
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

  void _tap() {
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
      child: _Round(context.words.commonClose, Icons.close, _leave),
    );
    if (state == FilmState.failed) {
      return [FilmStops(watching.trouble, 17), close];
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
                Positioned(
                  left: side,
                  right: wide ? edge.right + 20 : 16,
                  bottom: edge.bottom + (wide ? 10 : 22),
                  child: _foot(context),
                ),
              ],
            ),
          ),
        ),
      ),
    ];
  }

  Widget _transport(BuildContext context, FilmState state, bool wide) {
    final words = context.words;
    final big = wide ? 80.0 : 74.0;
    final playing = state == FilmState.playing || state == FilmState.waiting;
    Widget step(String name, WpSymbol symbol, int by) => _Round(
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
            if (sounds.length > 1)
              Builder(
                builder: (anchor) => _Round(
                  words.watchSound,
                  Icons.volume_up_outlined,
                  () => unawaited(_sound(anchor)),
                ),
              ),
          ],
        ),
        gap(8),
        BesideGlass(_line(context)),
      ],
    );
  }

  Future<void> _sound(BuildContext anchor) async {
    final player = watching.player;
    final names = trackNames(anchor.words, player.sounds);
    final chosen = await showGlassMenu<String>(
      anchor,
      dismiss: anchor.words.commonClose,
      heading: anchor.words.watchSound,
      items: [
        for (final (i, one) in player.sounds.indexed)
          GlassMenuItem(
            one.id,
            names[i],
            one.id == player.sound ? Icons.check : null,
          ),
      ],
    );
    if (chosen != null) await player.chooseSound(chosen);
  }

  Widget _line(BuildContext context) {
    final whole = watching.length ?? Duration.zero;
    final share = _drag ?? watching.share;
    final at = _drag == null ? watching.at : whole * share;
    final left = whole - at;
    final said = pauseClock(at);
    return Column(
      children: [
        SliderTheme(
          data: SliderTheme.of(context).copyWith(
            trackHeight: 6,
            thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 7),
            overlayShape: const RoundSliderOverlayShape(overlayRadius: 18),
          ),
          child: Semantics(
            label: context.words.watchPlace,
            child: ReaderSlider(
              value: share,
              activeColor: Colors.white,
              inactiveColor: Colors.white.withValues(alpha: .3),
              padding: const EdgeInsets.symmetric(vertical: 14),
              semanticFormatterCallback: (value) => pauseClock(whole * value),
              onChanged: (value) => setState(() => _drag = value),
              onChangeEnd: (value) {
                setState(() => _drag = null);
                _does(() => watching.goTo(whole * value));
              },
            ),
          ),
        ),
        Row(
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            text(said, 13, color: _soft, lines: 1),
            if (whole > Duration.zero)
              text(
                '-${pauseClock(left.isNegative ? Duration.zero : left)}',
                13,
                color: _soft,
                lines: 1,
              ),
          ],
        ),
      ],
    );
  }
}

class _Round extends StatelessWidget {
  const _Round(
    this.name,
    this.icon,
    this.run, {
    this.symbol,
    this.side = 44,
    this.mark = 22,
  });
  final String name;
  final IconData? icon;
  final WpSymbol? symbol;
  final VoidCallback run;
  final double side, mark;

  @override
  Widget build(BuildContext context) => GlassSurface(
    overArtwork: true,
    child: Press(
      name,
      run,
      SizedBox.square(
        dimension: side,
        child: Center(
          child: symbol == null
              ? WpGlyph(icon, size: mark, color: Colors.white)
              : SymbolView(symbol!, size: mark, color: Colors.white),
        ),
      ),
      radius: side / 2,
    ),
  );
}
