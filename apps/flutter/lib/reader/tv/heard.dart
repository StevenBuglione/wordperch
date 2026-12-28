import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../corners/icons.dart';
import '../couch/music.dart';
import '../front/couch/lit.dart';
import '../i18n/language.dart';
import '../i18n/moments.dart';
import '../library_session.dart';
import '../listen_options.dart' show sleepLabel;
import '../listening/heard_book.dart';
import '../listening/heard_words.dart';
import 'foot.dart';
import 'heard_panels.dart';
import 'heard_picture.dart';
import 'held.dart';
import 'pause/desk.dart';
import 'pause/line.dart';
import 'pause/speed.dart';
import 'pause/stage.dart';
import 'pause/view.dart';

class TvHeard extends StatefulWidget {
  const TvHeard(
    this.session,
    this.book,
    this.jacket, {
    required this.close,
    required this.leave,
    required this.goBack,
    this.instead,
    this.about,
    super.key,
  });
  final LibrarySession session;
  final HeardBook book;
  final CatalogBook jacket;
  final VoidCallback close, leave;
  final bool Function() goBack;
  final ValueChanged<CatalogBook>? instead, about;

  @override
  State<TvHeard> createState() => _TvHeardState();
}

class _TvHeardState extends State<TvHeard> implements PauseTrack {
  final _desk = PauseDesk();
  final _held = HeldKey();
  final _way = FocusNode(debugLabel: 'the way on');
  bool _asked = false;

  static const _stride = Duration(seconds: 15);
  static const _step = Duration(milliseconds: 90),
      _card = Duration(milliseconds: 150);

  HeardBook get book => widget.book;
  bool get _shown => book.refusal == null && (_asked || !book.canPause);

  @override
  void initState() {
    super.initState();
    _desk
      ..take(this)
      ..addListener(_changed);
    book.addListener(_changed);
  }

  @override
  void dispose() {
    book.removeListener(_changed);
    _desk
      ..removeListener(_changed)
      ..dispose();
    _held.dispose();
    _way.dispose();
    super.dispose();
  }

  void _changed() {
    if (_desk.quiet && book.canPause) _asked = false;
    if (!mounted) return;
    setState(() {});
    if (book.refusal != null) _offer();
  }

  @override
  int get first => 0;
  @override
  int get count => switch (book.timeAt()) {
    final time? => (time.whole.inSeconds / _stride.inSeconds).ceil(),
    null => 0,
  };
  @override
  int get here => switch (book.timeAt()) {
    final time? => (time.gone.inSeconds / _stride.inSeconds).round(),
    null => 0,
  };
  double get _share => switch (_desk.step) {
    final step? when count > 0 => (step / count).clamp(0.0, 1.0),
    _ => book.timeAt()?.share ?? 0,
  };

  @override
  Future<bool>? playFrom(int step) {
    book.seek(_share);
    return null;
  }

  void _toggle() {
    if (_desk.stepping) {
      unawaited(_desk.settle());
      if (book.canPause) return;
    }
    _asked = false;
    book.toggle();
  }

  void _offer() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (mounted && ModalRoute.of(context)?.isCurrent == true) {
      _way.requestFocus();
    }
  });

  ({String name, VoidCallback run}) _onward(ReaderStrings words) =>
      switch ((book.written, widget.instead)) {
        (final written?, final instead?) => (
          name: words.listenReadInstead,
          run: () => instead(written),
        ),
        _ => (name: words.composerBackToBook, run: widget.leave),
      };

  void _show() => setState(() => _asked = true);

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (event is KeyUpEvent) return KeyEventResult.ignored;
    if (book.refusal != null) {
      if (event.logicalKey != LogicalKeyboardKey.escape) {
        return KeyEventResult.ignored;
      }
      if (event is KeyDownEvent) widget.leave();
      return KeyEventResult.handled;
    }
    final down = event is KeyDownEvent, open = _desk.open && _shown;
    void across(int by) {
      if (!open) {
        if (_held.takes(event, _step)) book.skip(by);
      } else if (_held.takes(event, _desk.onLine ? _step : _card)) {
        _desk.across(_desk.onLine ? by * _held.reach : by);
      }
    }

    void jump(int by) {
      if (!_held.takes(event, _step)) return;
      _desk.stepping ? _desk.across(by * _held.reach) : book.skip(by);
    }

    switch (event.logicalKey) {
      case LogicalKeyboardKey.arrowLeft:
        across(-1);
      case LogicalKeyboardKey.arrowRight:
        across(1);
      case LogicalKeyboardKey.arrowUp || LogicalKeyboardKey.arrowDown
          when !open:
        if (down) _show();
      case LogicalKeyboardKey.arrowUp:
        if (down) _desk.up();
      case LogicalKeyboardKey.arrowDown:
        if (down) _desk.down();
      case LogicalKeyboardKey.contextMenu:
        if (down) _show();
      case LogicalKeyboardKey.select ||
          LogicalKeyboardKey.enter ||
          LogicalKeyboardKey.space:
        if (down) open && !_desk.onLine ? _desk.press() : _toggle();
      case LogicalKeyboardKey.mediaPlayPause:
        if (down) _toggle();
      case LogicalKeyboardKey.mediaPlay:
        if (down && !book.canPause) _toggle();
      case LogicalKeyboardKey.mediaPause || LogicalKeyboardKey.mediaStop:
        if (down && book.canPause) _toggle();
      case LogicalKeyboardKey.mediaRewind ||
          LogicalKeyboardKey.mediaTrackPrevious:
        jump(-1);
      case LogicalKeyboardKey.mediaFastForward ||
          LogicalKeyboardKey.mediaTrackNext:
        jump(1);
      case LogicalKeyboardKey.escape:
        if (down) _back();
      default:
        return KeyEventResult.ignored;
    }
    return KeyEventResult.handled;
  }

  void _back() {
    if (widget.goBack()) return;
    if (_desk.open && _desk.closes) {
      _asked = false;
      _desk.back();
    } else {
      widget.leave();
    }
  }

  void _serve(BuildContext context) {
    final words = context.words;
    _desk
      ..stays = (() =>
          ModalRoute.of(context)?.isCurrent != true ||
          MediaQuery.accessibleNavigationOf(context))
      ..buttons = [
        (
          name: words.settingsSpeed,
          value: speedSaid(words, book.rate),
          icon: Icons.speed,
          symbol: null,
          run: (button) => unawaited(_speed(button)),
        ),
        (
          name: words.readerListenSleepTimer,
          value: sleepLabel(book.sleep, words),
          icon: CornerIcons.sleep,
          symbol: null,
          run: (button) => unawaited(_sleep(button)),
        ),
      ]
      ..panels = heardPanels(
        words,
        book,
        close: widget.close,
        about: switch ((book.shelved, widget.about)) {
          (final shelved?, final about?) => () => about(shelved),
          _ => null,
        },
        music: switch (book.music) {
          final music? when music.offered => () => unawaited(
            openCouchMusic(context, music),
          ),
          _ => null,
        },
      );
  }

  Future<void> _speed(BuildContext context) async {
    final words = context.words;
    final rate = await showTvChoice(
      context,
      words.settingsSpeed,
      book.rates,
      book.rate,
      (rate) => speedSaid(words, rate),
    );
    if (rate != null) book.chooseRate(rate);
  }

  Future<void> _sleep(BuildContext context) async {
    final words = context.words;
    final timer = await showTvChoice(
      context,
      words.readerListenSleepTimer,
      book.timers,
      book.sleep,
      (timer) => sleepLabel(timer, words),
    );
    if (timer != null) book.setTimer(timer);
  }

  @override
  Widget build(BuildContext context) {
    _serve(context);
    return ToneScope(
      Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
      child: PopScope(
        canPop: false,
        onPopInvokedWithResult: (gone, _) {
          if (!gone) _back();
        },
        child: Focus(
          autofocus: book.refusal == null,
          onKeyEvent: _key,
          child: Stack(
            fit: StackFit.expand,
            children: [
              BookSky(widget.session, widget.jacket, veil: .06, picked: true),
              const TvHeardShade(),
              TvHeardPicture(
                widget.session,
                book,
                widget.jacket,
                paused: _shown,
                onward: book.refusal == null ? null : _onward(context.words),
                way: _way,
              ),
              if (book.refusal == null)
                PauseStage(
                  _desk,
                  paused: _shown,
                  playing: (context, {required covered}) => _foot(context),
                  view: _controls,
                ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _controls(BuildContext context, Animation<double> open) {
    final words = context.words;
    final chapter = book.chapterIn(words), left = book.bookLeft(words);
    final time = book.timeAt(_desk.stepping ? _share : null);
    return PauseView(
      _desk,
      open: open,
      picture: const SizedBox.shrink(),
      lead: chapter == null ? null : left,
      title: chapter ?? left ?? book.title,
      paused: !book.canPause,
      heard: true,
      time: (
        place: book.timeAt()?.share ?? 0,
        at: _share,
        gone: time == null ? '' : pauseClock(time.gone * (1 / book.rate)),
        left: time == null
            ? ''
            : words.tvPauseTimeLeft(pauseClock(time.left * (1 / book.rate))),
      ),
    );
  }

  Widget _foot(BuildContext context) {
    final words = context.words;
    final chapter = book.chapterIn(words), time = book.timeAt();
    final minutes = chapter == null ? null : book.chapterMinutes;
    final part = book.inPart(words);
    String? ends() {
      if (book.preparing) return words.tvListenGettingReady;
      if (minutes == null || time == null) return null;
      final at = DateTime.now().add(time.left * (1 / book.rate));
      final clock = clockTime(context, TimeOfDay.fromDateTime(at));
      return part
          ? words.listenPartEndsAt(clock)
          : words.listenChapterEndsAt(clock);
    }

    return Stack(
      fit: StackFit.expand,
      children: [
        TvFoot(
          share: _share,
          lead: chapter,
          left: minutes == null
              ? book.bookLeft(words) ?? ''
              : part
              ? words.readerMinutesLeftInPart(minutes, minutes)
              : words.readerMinutesLeftInChapter(minutes, minutes),
          right: ends(),
        ),
      ],
    );
  }
}
