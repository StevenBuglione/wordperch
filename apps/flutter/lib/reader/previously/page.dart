import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/reading_settings.dart';
import '../../domain/last_lines.dart';
import '../../domain/previously.dart';
import '../../domain/returning.dart';
import '../../kit.dart';
import '../front/couch/lit.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listen_controller.dart';
import '../reading_session.dart';
import '../tv/go.dart';
import '../tv/pages.dart';
import '../tv/said.dart';
import '../tv/side.dart';
import 'lines.dart';

Future<ReadingWay?> showPreviously(
  BuildContext context,
  LibrarySession session,
  CatalogBook book, {
  required Future<ReadingSession> opened,
  required Future<ListenController> voice,
}) => Navigator.of(context).push<ReadingWay>(
  PageRouteBuilder(
    transitionDuration: Duration.zero,
    reverseTransitionDuration: motion(context, 520),
    pageBuilder: (_, _, _) =>
        PreviouslyPage(session, book, opened: opened, voice: voice),
    transitionsBuilder: (_, shown, _, child) =>
        FadeTransition(opacity: shown, child: child),
  ),
);

class PreviouslyPage extends StatefulWidget {
  const PreviouslyPage(
    this.session,
    this.book, {
    required this.opened,
    required this.voice,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final Future<ReadingSession> opened;
  final Future<ListenController> voice;

  @override
  State<PreviouslyPage> createState() => _PreviouslyPageState();
}

class _PreviouslyPageState extends State<PreviouslyPage> {
  static const _title = Duration(milliseconds: 2600);
  static const _patience = Duration(seconds: 15);
  static const _voiceWakes = Duration(seconds: 45);
  static const _breath = Duration(milliseconds: 550);

  final _hurry = Completer<void>(), _answered = Completer<void>();
  StreamSubscription<BookReturn>? _asking;
  RecapLines? _source;
  ReadingSession? _r;
  ListenController? _player;
  List<RecapLine> _lines = const [];
  Timer? _next;
  int _at = -1, _turn = 0;
  bool _waits = false, _mute = false, _left = false;

  ReadingWay get _way => _r?.look.way == ReadingWay.focus || _mute
      ? ReadingWay.focus
      : ReadingWay.listen;

  @override
  void initState() {
    super.initState();
    unawaited(_tell());
  }

  @override
  void dispose() {
    _next?.cancel();
    unawaited(_asking?.cancel());
    _player?.removeListener(_heard);
    super.dispose();
  }

  Future<BookReturn?> _look() async {
    try {
      return await widget.session.catchUps
          ?.look(widget.book.id)
          .timeout(const Duration(seconds: 6));
    } on Object catch (_) {
      return null;
    }
  }

  Future<ListenController?> _voice() async {
    try {
      return await widget.voice.timeout(const Duration(seconds: 3));
    } on Object catch (_) {
      return null;
    }
  }

  Future<void> _tell() async {
    final title = Future<void>.delayed(_title), looking = _look();
    final ReadingSession r;
    try {
      r = await widget.opened;
    } on Object catch (_) {
      return _leave(ReadingWay.listen);
    }
    if (_left) return;
    if (r.original) return _leave(ReadingWay.page);
    _r = r;
    final source = _source = RecapLines(r);
    final player = await _voice();
    if (_left) return;
    if (player != null) {
      if (player.canPause) player.pause();
      _player = player..addListener(_heard);
    }
    _arrange(const [], await source.last);
    final found = await looking;
    if (_left) return;
    if (found != null) await _heardFrom(found);
    final asks = found?.askable ?? false;
    if (_left) return;
    if (asks && widget.session.reader.canAsk) {
      _ask();
    } else if (_lines.isEmpty) {
      return _leave(_way);
    }
    await Future.any([title, _hurry.future]);
    if (_left) return;
    if (_asking != null && _lines.every((line) => line.last)) {
      setState(() => _waits = true);
      final patience = Completer<void>();
      _next = Timer(_patience, patience.complete);
      await Future.any([patience.future, _hurry.future, _answered.future]);
      _next?.cancel();
    }
    if (!_left && _at < 0) _show(0);
  }

  void _ask() => _asking = widget.session.catchUps!
      .ask(widget.book.id)
      .listen(
        (next) async {
          await _heardFrom(next);
          if (next.answer != CatchUpAnswer.making && !_answered.isCompleted) {
            _answered.complete();
          }
        },
        onError: (Object _) {
          if (!_answered.isCompleted) _answered.complete();
        },
      );

  Future<void> _heardFrom(BookReturn found) async {
    final source = _source;
    if (source == null || found.again) return;
    final moments = await source.moments(found.story), last = await source.last;
    if (mounted && !_left) _arrange(moments, last);
  }

  void _arrange(List<RecapLine> moments, List<RecapLine> last) {
    if (_left || !mounted) return;
    setState(
      () => _lines = Previously.arrange(
        _lines.take(_at + 1).toList(),
        moments,
        last,
      ),
    );
  }

  void _show(int to) {
    if (_left) return;
    if (to >= _lines.length) return _leave(_way);
    setState(() {
      _at = math.max(0, to);
      _waits = false;
    });
    unawaited(_say(_lines[_at]));
  }

  Future<void> _say(RecapLine line) async {
    final turn = ++_turn;
    _next?.cancel();
    final player = _player;
    if (MediaQuery.accessibleNavigationOf(context)) return;
    final spoken = !_mute && player != null && line.words.isNotEmpty;
    final least = unhurried(
      [if (line.said.isNotEmpty) line.said, if (!spoken) line.words].join(' '),
    );
    final took = Stopwatch()..start();
    if (spoken) {
      _next = Timer(unhurried('${line.said} ${line.words}') + _breath, () {
        if (!player.heard) _show(_at + 1);
      });
      final done = await player
          .recite(line.href, line.start, line.words)
          .timeout(
            unhurried(line.words) * 3 + _voiceWakes,
            onTimeout: () => false,
          );
      if (_left || !mounted || turn != _turn || done == null) return;
      _next?.cancel();
      if (!done) {
        _mute = true;
        return unawaited(_say(line));
      }
    } else if (player?.sounding ?? false) {
      player!.pause();
    }
    final rest = line.said.isEmpty && spoken
        ? Duration.zero
        : least - took.elapsed;
    _next = Timer(rest > _breath ? rest : _breath, () => _show(_at + 1));
  }

  void _heard() {
    if (_player!.playing) _leave(ReadingWay.listen);
  }

  void _stop() {
    _left = true;
    _turn++;
    _next?.cancel();
    final player = _player?..removeListener(_heard);
    if (player != null && player.sounding && !player.playing) player.pause();
  }

  void _leave(ReadingWay way) {
    if (_left || !mounted) return;
    _stop();
    Navigator.pop(context, way);
  }

  void _on() {
    if (_at >= 0) return _show(_at + 1);
    if (!_hurry.isCompleted) _hurry.complete();
  }

  static final _skips = {
    LogicalKeyboardKey.select,
    LogicalKeyboardKey.enter,
    LogicalKeyboardKey.numpadEnter,
    LogicalKeyboardKey.gameButtonA,
    LogicalKeyboardKey.space,
    LogicalKeyboardKey.mediaPlay,
    LogicalKeyboardKey.mediaPlayPause,
  };

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    final key = event.logicalKey;
    final down = event is KeyDownEvent;
    if (_skips.contains(key)) {
      if (down && _r != null) _leave(_way);
      return KeyEventResult.handled;
    }
    switch (key) {
      case LogicalKeyboardKey.escape:
        if (down) Navigator.pop(context);
      case LogicalKeyboardKey.arrowRight ||
          LogicalKeyboardKey.mediaFastForward ||
          LogicalKeyboardKey.mediaTrackNext:
        if (down) _on();
      case LogicalKeyboardKey.arrowLeft ||
          LogicalKeyboardKey.mediaRewind ||
          LogicalKeyboardKey.mediaTrackPrevious:
        if (down && _at >= 0) _show(_at - 1);
      case LogicalKeyboardKey.arrowUp || LogicalKeyboardKey.arrowDown:
        break;
      default:
        return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  double get _dark => _at < 0
      ? .56
      : _lines[_at].last
      ? 0
      : .44 - .3 * _at / _lines.length;

  @override
  Widget build(BuildContext context) => PopScope(
    onPopInvokedWithResult: (popped, _) {
      if (popped && !_left) _stop();
    },
    child: ToneScope(
      Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
      child: Builder(
        builder: (context) => Scaffold(
          backgroundColor: Tones.of(context).canvas,
          body: Focus(
            autofocus: true,
            onKeyEvent: _key,
            child: Stack(
              fit: StackFit.expand,
              children: [
                BookSky(widget.session, widget.book),
                AnimatedOpacity(
                  opacity: _dark,
                  duration: motion(context, 1100),
                  child: const ColoredBox(color: Colors.black),
                ),
                Positioned(
                  left: TvSide.edge,
                  top: 0,
                  bottom: TvPages.foot + 20,
                  width: TvSide.words,
                  child: AnimatedSwitcher(
                    duration: motion(context, 760),
                    reverseDuration: motion(context, 300),
                    switchInCurve: const Interval(.4, 1, curve: Curves.easeOut),
                    layoutBuilder: (now, before) => Stack(
                      fit: StackFit.expand,
                      children: [...before, ?now],
                    ),
                    child: _at < 0 ? _card(context) : _line(context),
                  ),
                ),
                if (_r case final r? when _way == ReadingWay.listen)
                  AnimatedOpacity(
                    opacity: _at >= 0 && _lines[_at].last ? 1 : 0,
                    duration: motion(context, 900),
                    child: TvSide(widget.session, widget.book, r),
                  ),
                Positioned(
                  right: TvSide.edge,
                  bottom: TvPages.rowBottom,
                  child: TvGo(
                    context.words.tvPreviouslySkip,
                    run: () => _leave(_way),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    ),
  );

  Widget _card(BuildContext context) {
    final words = context.words;
    return Semantics(
      key: const ValueKey('title'),
      liveRegion: true,
      container: true,
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            words.tvPreviously,
            34,
            weight: FontWeight.w600,
            color: white.withValues(alpha: .84),
            lines: 1,
          ),
          gap(14),
          text(
            widget.book.title,
            96,
            book: true,
            weight: FontWeight.w500,
            tracking: -1.6,
            height: 1.1,
            lines: 3,
          ),
          gap(30),
          AnimatedOpacity(
            opacity: _waits ? 1 : 0,
            duration: motion(context, 600),
            child: ExcludeSemantics(
              excluding: !_waits,
              child: text(
                words.tvPreviouslyLooking,
                29,
                color: white.withValues(alpha: .74),
                lines: 2,
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _line(BuildContext context) {
    final line = _lines[_at];
    final told = line.said.isNotEmpty && line.words.isNotEmpty;
    final before = _at > 0 && line.last ? _lines[_at - 1] : null;
    return Semantics(
      key: ValueKey(line.last ? 'last' : line),
      liveRegion: true,
      container: true,
      onTap: MediaQuery.accessibleNavigationOf(context) ? _on : null,
      child: told
          ? _Told(line)
          : TvSaid(
              _at,
              line.words.isEmpty ? line.said : line.words,
              before: before != null && before.last
                  ? TvSaid.near(context, before.words)
                  : null,
            ),
    );
  }
}

class _Told extends StatelessWidget {
  const _Told(this.line);
  final RecapLine line;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: TvSide.edge),
    child: FittedBox(
      fit: BoxFit.scaleDown,
      alignment: AlignmentDirectional.centerStart,
      child: SizedBox(
        width: TvSide.words,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            text(
              line.said,
              40,
              weight: FontWeight.w600,
              tracking: -.5,
              height: 1.3,
              color: white.withValues(alpha: .84),
            ),
            gap(34),
            text(
              line.words,
              TvSaid.size(line.words.length),
              book: true,
              weight: FontWeight.w500,
              height: 1.2,
              tracking: -.8,
            ),
          ],
        ),
      ),
    ),
  );
}
