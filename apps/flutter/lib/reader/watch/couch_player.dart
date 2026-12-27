import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../data/watching.dart';
import '../../kit.dart';
import '../../ui/couch/button.dart';
import '../../ui/couch/glass.dart';
import '../../ui/symbol_view.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../tv/held.dart';
import '../tv/pause/desk.dart';
import '../tv/pause/line.dart';
import '../tv/pause/view.dart';
import '../tv/side.dart';
import 'film_on_tv.dart';
import 'film_outside.dart';
import 'film_panels.dart';
import 'film_screen.dart';
import 'next_card.dart';
import 'silent_film.dart';
import 'words.dart';

class CouchPlayer extends StatefulWidget {
  const CouchPlayer(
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
  State<CouchPlayer> createState() => _CouchPlayerState();
}

class _CouchPlayerState extends State<CouchPlayer>
    with SingleTickerProviderStateMixin
    implements PauseTrack {
  late final watching = widget.watching;
  final desk = PauseDesk();
  final _node = FocusNode(debugLabel: 'the film');
  final _nextNode = FocusScopeNode(debugLabel: 'the next episode');
  bool _offers = false;
  late final _told = FilmOnTv(watching, resume: _resume);
  late final _outside = FilmOutside(
    _told,
    widget.session.films,
    widget.session.sounding,
  );
  final _held = HeldKey();
  late final _open = AnimationController(vsync: this);
  Timer? _brief;
  int _way = 0;

  static const _step = Duration(milliseconds: 240);
  static const _across = Duration(milliseconds: 130);
  static const _briefly = Duration(milliseconds: 2600);

  static final _confirm = {
    LogicalKeyboardKey.select,
    LogicalKeyboardKey.enter,
    LogicalKeyboardKey.numpadEnter,
    LogicalKeyboardKey.gameButtonA,
    LogicalKeyboardKey.space,
  };

  bool get _paused => watching.state == FilmState.paused && !watching.over;
  bool get _nextShown => watching.over && watching.next != null;

  @override
  void initState() {
    super.initState();
    widget.session.sounding
      ..hush()
      ..addListener(_yield);
    desk
      ..take(this)
      ..stays = () =>
          !mounted ||
          ModalRoute.of(context)?.isCurrent != true ||
          MediaQuery.accessibleNavigationOf(context);
    watching.addListener(_changed);
    if (widget.session.api.isDisplay) widget.session.showFilmOnTv(_told);
    unawaited(widget.session.films.look());
    unawaited(
      watching.start(
        widget.card,
        trailer: widget.trailer,
        beginning: widget.beginning,
        at: widget.from,
      ),
    );
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _outside.speak(context.words);
    _open
      ..duration = motion(context, 320)
      ..reverseDuration = motion(context, 220);
  }

  @override
  void dispose() {
    _outside.dispose();
    widget.session.sounding.removeListener(_yield);
    _brief?.cancel();
    widget.session.leaveFilmOnTv(_told);
    watching
      ..removeListener(_changed)
      ..dispose();
    desk.dispose();
    _held.dispose();
    _open.dispose();
    _node.dispose();
    _nextNode.dispose();
    super.dispose();
  }

  void _yield() {
    if (widget.session.sounding.on) unawaited(watching.pause());
  }

  final _silent = SilentFilm();

  void _changed() {
    if (!mounted) return;
    _silent.look(context, watching);
    if (watching.over && watching.next == null) return _leave();
    final offers = _nextShown || watching.trouble == FilmTrouble.away;
    if (_offers != offers) {
      _offers = offers;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) (_offers ? _nextNode : _node).requestFocus();
      });
    }
    final paused = _paused;
    if (paused != desk.open) {
      desk.show(open: paused);
      unawaited(paused ? _open.forward() : _open.reverse());
    }
  }

  static const _unit = Watching.stride;

  @override
  int get first => -(watching.at.inMilliseconds / _unit.inMilliseconds).ceil();
  @override
  int get here => 0;
  @override
  int get count {
    final whole = watching.length ?? watching.at;
    final left = (whole - watching.at).inMilliseconds;
    return 1 - first + (left / _unit.inMilliseconds).floor().clamp(0, 1 << 20);
  }

  Duration _at(int step) {
    final at = watching.at + _unit * step;
    return at < Duration.zero ? Duration.zero : at;
  }

  @override
  Future<bool>? playFrom(int step) {
    unawaited(watching.goTo(_at(step)));
    return null;
  }

  void _resume() {
    final going = desk.settle();
    if (going != null) unawaited(going);
    unawaited(watching.resume());
  }

  void _leave([FilmExit? exit]) {
    if (ModalRoute.of(context)?.isCurrent ?? false) {
      Navigator.pop(context, exit);
    }
  }

  void _back() {
    if (watching.nextIn != null) return watching.stayHere();
    if (_paused && desk.closes) return desk.back();
    _leave();
  }

  void _along(KeyEvent event, int by) {
    if (!_held.takes(event, _step)) return;
    if (_paused) return desk.along(by * _held.reach);
    if (watching.trailer || watching.trouble != null) return;
    unawaited(watching.step(by * _held.reach));
    _brief?.cancel();
    _brief = Timer(_briefly, () => setState(() => _way = 0));
    setState(() => _way = by);
  }

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    final key = event.logicalKey;
    if (key == LogicalKeyboardKey.goBack) return KeyEventResult.ignored;
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    if (key == LogicalKeyboardKey.escape) {
      if (event is KeyDownEvent) _back();
      return KeyEventResult.handled;
    }
    if (_offers) return KeyEventResult.ignored;
    return _does(key, event) ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  bool _does(LogicalKeyboardKey key, KeyEvent event) {
    final pressed = event is KeyDownEvent;
    final rtl = Directionality.of(context) == TextDirection.rtl ? -1 : 1;
    switch (key) {
      case LogicalKeyboardKey.arrowRight:
        _sideways(event, rtl);
      case LogicalKeyboardKey.arrowLeft:
        _sideways(event, -rtl);
      case LogicalKeyboardKey.mediaFastForward ||
          LogicalKeyboardKey.mediaTrackNext:
        _along(event, 1);
      case LogicalKeyboardKey.mediaRewind ||
          LogicalKeyboardKey.mediaTrackPrevious:
        _along(event, -1);
      case LogicalKeyboardKey.mediaPlay:
        if (pressed) _resume();
      case LogicalKeyboardKey.mediaPause || LogicalKeyboardKey.mediaStop:
        if (pressed) unawaited(watching.pause());
      case LogicalKeyboardKey.mediaPlayPause:
        if (pressed) _toggle();
      case LogicalKeyboardKey.arrowUp:
        if (pressed) _paused ? desk.up() : unawaited(watching.pause());
      case LogicalKeyboardKey.arrowDown || LogicalKeyboardKey.contextMenu:
        if (pressed) _paused ? desk.down() : unawaited(watching.pause());
      case _ when _confirm.contains(key):
        if (pressed) _press();
      default:
        return false;
    }
    return true;
  }

  void _sideways(KeyEvent event, int by) {
    if (!_paused || desk.onLine) return _along(event, by);
    if (_held.takes(event, _across)) desk.across(by);
  }

  void _toggle() => _paused ? _resume() : unawaited(watching.toggle());

  void _press() {
    if (watching.trouble != null) return unawaited(watching.again());
    if (!_paused || desk.onLine) return _toggle();
    desk.press();
  }

  @override
  Widget build(BuildContext context) => PopScope(
    canPop: false,
    onPopInvokedWithResult: (gone, _) {
      if (!gone) _back();
    },
    child: ToneScope(
      Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
      child: FlatGlass(
        true,
        child: Material(
          type: MaterialType.transparency,
          child: Focus(
            focusNode: _node,
            autofocus: true,
            onKeyEvent: _key,
            child: Stack(
              fit: StackFit.expand,
              children: [
                FilmScreen(watching.player),
                ListenableBuilder(
                  listenable: Listenable.merge([watching, desk, _open]),
                  builder: (context, _) => _over(context),
                ),
              ],
            ),
          ),
        ),
      ),
    ),
  );

  Widget _over(BuildContext context) {
    final state = watching.state, card = watching.card ?? widget.card;
    if (state == FilmState.failed) {
      return ColoredBox(
        color: Colors.black,
        child: FilmStops(
          watching.trouble,
          34,
          file: watching.file,
          again: FocusScope(
            node: _nextNode,
            child: CouchButton(
              context.words.commonTryAgain,
              null,
              () => unawaited(watching.again()),
              first: true,
            ),
          ),
        ),
      );
    }
    final brief = _way != 0 && !_paused && !_nextShown;
    return Stack(
      fit: StackFit.expand,
      children: [
        if (watching.player.line case final line? when !_paused && !_nextShown)
          Positioned(
            left: 240,
            right: 240,
            bottom: brief ? 190 : 76,
            child: Center(child: FilmLine(line, 44)),
          ),
        if (state == FilmState.opening || state == FilmState.waiting)
          const FilmWaits(72),
        if (brief) _brieflyShown(context, card),
        if (!_open.isDismissed && !watching.over) _pause(context, card),
        if (_nextShown) _next(context, watching.next!),
      ],
    );
  }

  Widget _next(BuildContext context, VideoCard next) => Align(
    alignment: Alignment.bottomRight,
    child: Padding(
      padding: const EdgeInsets.all(56),
      child: SizedBox(
        width: 520,
        child: CouchGlass(
          radius: 44,
          child: Padding(
            padding: const EdgeInsets.all(30),
            child: FocusScope(
              node: _nextNode,
              child: NextCard(
                watching,
                next,
                child: CouchButton(
                  watching.asks
                      ? context.words.watchKeepGoing
                      : context.words.watchPlayNow,
                  Icons.play_arrow,
                  () => unawaited(watching.playNext()),
                  first: true,
                ),
              ),
            ),
          ),
        ),
      ),
    ),
  );

  PauseTime _time(int? step) {
    final whole = watching.length ?? Duration.zero;
    final at = step == null ? watching.at : _at(step);
    final left = whole - at;
    double share(Duration time) => whole.inMilliseconds <= 0
        ? 0
        : (time.inMilliseconds / whole.inMilliseconds).clamp(0, 1);
    return (
      place: share(watching.at),
      at: share(at),
      gone: pauseClock(at),
      left: whole <= Duration.zero
          ? ''
          : '-${pauseClock(left.isNegative ? Duration.zero : left)}',
    );
  }

  static const _shade = DecoratedBox(
    decoration: BoxDecoration(
      gradient: LinearGradient(
        begin: Alignment.bottomCenter,
        end: Alignment.topCenter,
        colors: [Color(0xe0000000), Color(0x99000000), Color(0x00000000)],
        stops: [0, .28, .62],
      ),
    ),
  );

  Widget _brieflyShown(BuildContext context, VideoCard card) {
    final time = _time(null), words = context.words;
    return Stack(
      fit: StackFit.expand,
      children: [
        const Positioned(
          left: 0,
          right: 0,
          bottom: 0,
          height: 380,
          child: _shade,
        ),
        Positioned(
          left: TvSide.edge,
          right: TvSide.edge,
          bottom: 120,
          child: Row(
            children: [
              SymbolView(
                _way < 0 ? WpSymbol.back10 : WpSymbol.ahead10,
                size: 64,
                color: Colors.white,
                label: _way < 0 ? words.watchBackTen : words.watchForwardTen,
              ),
            ],
          ),
        ),
        Positioned(
          left: TvSide.edge,
          right: TvSide.edge,
          bottom: 34,
          child: PauseLine(
            place: time.at,
            at: time.at,
            gone: time.gone,
            left: time.left,
            lit: true,
            mark: Colors.white,
            paused: false,
          ),
        ),
      ],
    );
  }

  Widget _pause(BuildContext context, VideoCard card) {
    final words = context.words, about = watching.about;
    final panels = FilmPanels(context, watching, _leave, desk.stir);
    desk
      ..buttons = panels.buttons
      ..panels = watching.trailer ? const [] : panels.all;
    final within = card.within;
    final lead = watching.trailer
        ? [words.watchTrailer]
        : within == null
        ? [if (card.year case final year?) '$year', ?about?.genres.firstOrNull]
        : [?within.long(words), card.title];
    return PauseView(
      desk,
      open: _open,
      picture: FadeTransition(opacity: _open, child: _shade),
      lead: lead.isEmpty ? null : lead.join('  ·  '),
      title: filmName(words, card),
      time: _time(desk.step),
      mark: Colors.white,
      here: words.watchFromHere,
    );
  }
}
