import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../kit.dart';
import '../../ui/symbol_view.dart';
import '../corners/icons.dart';
import '../display_options.dart';
import '../focus/turn_stage.dart';
import '../i18n/language.dart';
import '../reading_session.dart';
import '../tv_controls.dart';
import 'held.dart';
import 'pages.dart';
import 'row.dart';

class TvActs {
  const TvActs({
    required this.contents,
    required this.bookmark,
    required this.themes,
    required this.more,
    required this.finish,
    required this.back,
    this.ask,
    this.xray,
  });
  final VoidCallback contents, bookmark, themes, more, finish, back;
  final VoidCallback? ask, xray;
}

class TvDesk extends StatefulWidget {
  const TvDesk(
    this.tv, {
    required this.shown,
    required this.reveal,
    required this.hide,
    required this.acts,
    required this.child,
    super.key,
  });
  final TvControls tv;
  final bool shown;
  final VoidCallback reveal, hide;
  final TvActs acts;
  final Widget child;

  @override
  State<TvDesk> createState() => _TvDeskState();
}

class _TvDeskState extends State<TvDesk> {
  final _node = FocusNode(debugLabel: 'the book');
  final _held = HeldKey();
  final _pressed = <LogicalKeyboardKey>{};
  Timer? _idle, _pace, _swap;
  int _at = 0;
  bool _carriesOn = false, _went = false;
  num? _speed;

  static const _patience = Duration(seconds: 6);
  static const _page = Duration(milliseconds: 420);
  static const _step = Duration(milliseconds: 240);
  static const _long = Duration(milliseconds: 500);

  TvControls get tv => widget.tv;
  ReadingSession get r => tv.r;

  @override
  void initState() {
    super.initState();
    tv.addListener(_changed);
    _speed = tv.speed;
  }

  @override
  void didUpdateWidget(TvDesk old) {
    super.didUpdateWidget(old);
    if (old.tv != tv) {
      old.tv.removeListener(_changed);
      tv.addListener(_changed);
    }
    if (widget.shown && !old.shown) {
      _at = CornerView.order.indexOf(switch (tv.way) {
        ReadingWay.focus => ReadingWay.listen,
        ReadingWay.listen => ReadingWay.focus,
        ReadingWay.page => ReadingWay.page,
      });
      _wait();
    }
    if (!widget.shown) {
      _idle?.cancel();
      if (old.shown) _went = false;
    }
  }

  void _changed() {
    if (!mounted) return;
    final speed = tv.speed;
    if (speed == _speed) return;
    final told = _speed != null && speed != null && tv.way == ReadingWay.focus;
    _speed = speed;
    if (!told) return;
    _pace?.cancel();
    setState(
      () => _pace = Timer(
        const Duration(milliseconds: 1500),
        () => setState(() => _pace = null),
      ),
    );
  }

  void _wait() {
    _idle?.cancel();
    _idle = Timer(_patience, () {
      if (!mounted || !widget.shown) return;
      final busy =
          ModalRoute.of(context)?.isCurrent != true ||
          MediaQuery.accessibleNavigationOf(context) ||
          r.look.enabled('detail');
      busy ? _wait() : widget.hide();
    });
  }

  @override
  void dispose() {
    tv.removeListener(_changed);
    _idle?.cancel();
    _pace?.cancel();
    _swap?.cancel();
    _held.dispose();
    _node.dispose();
    super.dispose();
  }

  List<List<TvItem>> _items(ReaderStrings w) {
    TvItem mark(
      String name,
      VoidCallback run, {
      IconData? icon,
      WpSymbol? symbol,
      bool chosen = false,
    }) => (
      name: name,
      icon: icon,
      symbol: symbol,
      chosen: chosen,
      spelled: false,
      run: run,
    );
    return [
      [
        for (final way in CornerView.order)
          (
            name: way.named(w),
            icon: null,
            symbol: way.mark,
            chosen: way == tv.way,
            spelled: true,
            run: () => _choose(way),
          ),
      ],
      [
        mark(
          w.readerContents,
          widget.acts.contents,
          icon: CornerIcons.contents,
        ),
        mark(
          tv.bookmarked ? w.readerRemoveBookmark : w.clientAddBookmark,
          widget.acts.bookmark,
          symbol: tv.bookmarked ? WpSymbol.bookmarkFilled : WpSymbol.bookmark,
          chosen: tv.bookmarked,
        ),
        if (widget.acts.ask case final run?)
          mark(w.readerAsk, run, icon: CornerIcons.ask),
        if (widget.acts.xray case final run?)
          mark(w.settingsXray, run, icon: CornerIcons.xray),
        mark(
          w.readerThemesSettings,
          widget.acts.themes,
          icon: CornerIcons.themes,
        ),
        mark(w.readerMore, widget.acts.more, icon: CornerIcons.more),
      ],
    ];
  }

  void _choose(ReadingWay way) {
    final goesOn = tv.playing || _went;
    widget.hide();
    if (way == tv.way) return;
    way == ReadingWay.page || tv.way == ReadingWay.page
        ? tv.setMode(way)
        : tv.swap(goesOn: goesOn);
  }

  static final _confirm = {
    LogicalKeyboardKey.select,
    LogicalKeyboardKey.enter,
    LogicalKeyboardKey.numpadEnter,
    LogicalKeyboardKey.gameButtonA,
  };

  KeyEventResult _key(FocusNode _, KeyEvent event) {
    if (event is KeyDownEvent) _pressed.add(event.logicalKey);
    if (event is KeyRepeatEvent && !_pressed.contains(event.logicalKey)) {
      return KeyEventResult.handled;
    }
    if (event is KeyUpEvent) {
      _pressed.remove(event.logicalKey);
      if (_confirm.contains(event.logicalKey)) _swap?.cancel();
      if (!_carriesOn) return KeyEventResult.ignored;
      _carriesOn = false;
      tv.play();
      return KeyEventResult.handled;
    }
    final key = event.logicalKey;
    if (key == LogicalKeyboardKey.escape) {
      if (event is KeyDownEvent) widget.acts.back();
      return KeyEventResult.handled;
    }
    if (r.turns.active && tv.way == ReadingWay.focus) {
      return _onTurn(key, event)
          ? KeyEventResult.handled
          : KeyEventResult.ignored;
    }
    if (_media(key, event)) return KeyEventResult.handled;
    final done = widget.shown
        ? _inRow(key, event)
        : switch (tv.way) {
            ReadingWay.page => _onPage(key, event),
            ReadingWay.focus => _onWord(key, event),
            ReadingWay.listen => _onVoice(key, event),
          };
    return done ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  bool _onTurn(LogicalKeyboardKey key, KeyEvent event) {
    final stage = r.turns, choices = stage.choices;
    final confirmed =
        _confirm.contains(key) ||
        key == LogicalKeyboardKey.mediaPlay ||
        key == LogicalKeyboardKey.mediaPlayPause;
    if (confirmed) {
      if (event is! KeyDownEvent) return true;
      switch (stage.pointed) {
        case null || TurnChoice.proceed:
          stage.go?.call();
        case final choice:
          stage.acts?.leave(choice);
      }
      return true;
    }
    if (!stage.waiting) {
      stage.hold?.call();
      return true;
    }
    final at = choices.indexOf(stage.pointed ?? TurnChoice.proceed);
    switch (key) {
      case LogicalKeyboardKey.arrowUp:
        stage.point(TurnChoice.proceed);
      case LogicalKeyboardKey.arrowDown when at == 0:
        stage.point(choices[1]);
      case LogicalKeyboardKey.arrowLeft when at > 1:
        stage.point(choices[at - 1]);
      case LogicalKeyboardKey.arrowRight when at > 0:
        stage.point(choices[(at + 1).clamp(1, choices.length - 1)]);
      default:
        return key != LogicalKeyboardKey.escape &&
            key != LogicalKeyboardKey.goBack;
    }
    return true;
  }

  bool _media(LogicalKeyboardKey key, KeyEvent event) {
    switch (key) {
      case LogicalKeyboardKey.mediaPlayPause:
        if (event is KeyDownEvent) _play(tv.playPause);
      case LogicalKeyboardKey.mediaPlay:
        if (event is KeyDownEvent) _play(tv.play);
      case LogicalKeyboardKey.mediaPause || LogicalKeyboardKey.mediaStop:
        if (event is KeyDownEvent) tv.pause();
      case LogicalKeyboardKey.mediaRewind ||
          LogicalKeyboardKey.mediaTrackPrevious:
        _along(event, -1);
      case LogicalKeyboardKey.mediaFastForward ||
          LogicalKeyboardKey.mediaTrackNext:
        _along(event, 1);
      default:
        return false;
    }
    return true;
  }

  void _play(VoidCallback run) {
    if (tv.way != ReadingWay.page) return run();
    widget.hide();
    tv.startListening();
  }

  void _along(KeyEvent event, int sign) {
    if (tv.way == ReadingWay.page) {
      if (_held.takes(event, _page)) {
        sign > 0 ? tv.nextPage() : tv.previousPage();
      }
      return;
    }
    if (!_held.takes(event, _step)) return;
    if (_held.held && tv.playing) {
      _carriesOn = true;
      tv.pause();
    }
    for (var i = 0; i < _held.reach; i++) {
      sign > 0 ? tv.forward() : tv.back();
    }
  }

  bool _inRow(LogicalKeyboardKey key, KeyEvent event) {
    _wait();
    final items = _items(context.words).expand((group) => group).toList();
    void to(int next) => setState(() => _at = next.clamp(0, items.length - 1));
    final rtl = Directionality.of(context) == TextDirection.rtl;
    if (key == LogicalKeyboardKey.arrowLeft) {
      to(_at + (rtl ? 1 : -1));
    } else if (key == LogicalKeyboardKey.arrowRight) {
      to(_at + (rtl ? -1 : 1));
    } else if (key == LogicalKeyboardKey.arrowUp ||
        key == LogicalKeyboardKey.contextMenu) {
      widget.hide();
    } else if (_confirm.contains(key)) {
      if (event is KeyDownEvent) items[_at.clamp(0, items.length - 1)].run();
    } else {
      return key == LogicalKeyboardKey.arrowDown;
    }
    return true;
  }

  bool _onPage(LogicalKeyboardKey key, KeyEvent event) {
    switch (key) {
      case LogicalKeyboardKey.arrowRight ||
          LogicalKeyboardKey.pageDown ||
          LogicalKeyboardKey.space:
        _along(event, 1);
      case LogicalKeyboardKey.arrowLeft || LogicalKeyboardKey.pageUp:
        _along(event, -1);
      case LogicalKeyboardKey.arrowDown || LogicalKeyboardKey.contextMenu:
        _reveal(event);
      case _ when _confirm.contains(key):
        if (event is! KeyDownEvent) break;
        tv.finished ? widget.acts.finish() : widget.reveal();
      default:
        return key == LogicalKeyboardKey.arrowUp;
    }
    return true;
  }

  void _reveal(KeyEvent event) {
    if (event is KeyDownEvent) widget.reveal();
  }

  bool _onWord(LogicalKeyboardKey key, KeyEvent event) {
    switch (key) {
      case LogicalKeyboardKey.arrowRight:
        _along(event, 1);
      case LogicalKeyboardKey.arrowLeft:
        _along(event, -1);
      case LogicalKeyboardKey.contextMenu:
        _went = tv.playing;
        tv.pause();
        _reveal(event);
      case LogicalKeyboardKey.arrowUp when tv.playing:
        if (_held.takes(event, _step)) tv.faster();
      case LogicalKeyboardKey.arrowDown when tv.playing:
        if (_held.takes(event, _step)) tv.slower();
      case LogicalKeyboardKey.arrowUp || LogicalKeyboardKey.arrowDown:
        _reveal(event);
      case _ when _confirm.contains(key) || key == LogicalKeyboardKey.space:
        _toggle(event);
      default:
        return false;
    }
    return true;
  }

  bool _onVoice(LogicalKeyboardKey key, KeyEvent event) {
    switch (key) {
      case LogicalKeyboardKey.arrowRight:
        _along(event, 1);
      case LogicalKeyboardKey.arrowLeft:
        _along(event, -1);
      case LogicalKeyboardKey.arrowUp ||
          LogicalKeyboardKey.arrowDown ||
          LogicalKeyboardKey.contextMenu:
        _reveal(event);
      case _ when _confirm.contains(key) || key == LogicalKeyboardKey.space:
        if (tv.finished) {
          if (event is KeyDownEvent) widget.acts.finish();
        } else {
          _toggle(event);
        }
      default:
        return false;
    }
    return true;
  }

  void _toggle(KeyEvent event) {
    if (event is! KeyDownEvent) return;
    final way = tv.way, goesOn = tv.playing;
    tv.playPause();
    _swap?.cancel();
    if (event.logicalKey == LogicalKeyboardKey.space) return;
    _swap = Timer(_long, () {
      if (mounted && tv.way == way) tv.swap(goesOn: goesOn);
    });
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return Focus(
      focusNode: _node,
      autofocus: true,
      onKeyEvent: _key,
      child: Stack(
        fit: StackFit.expand,
        children: [
          widget.child,
          if (_pace != null)
            Positioned(
              left: 0,
              right: 0,
              bottom: TvPages.rowBottom + 16,
              child: Center(
                child: text(
                  words.readerWpm(r.wpm),
                  31,
                  weight: FontWeight.w600,
                  color: muted,
                ),
              ),
            ),
          Positioned(
            left: 96,
            right: 96,
            bottom: TvPages.rowBottom,
            height: TvPages.rowHeight,
            child: Center(
              child: ListenableBuilder(
                listenable: tv,
                builder: (context, _) => TvRow(
                  _items(words),
                  at: _at,
                  shown: widget.shown,
                  ink: tv.way == ReadingWay.listen
                      ? white
                      : PageTone.of(context, r).palette(context).ink,
                  point: (index) => setState(() => _at = index),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
