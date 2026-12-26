import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../domain/change_marks.dart';
import 'artwork.dart';
import 'front/couch/poster.dart';
import 'front/couch/shelved.dart';

class ChangesElsewhere {
  ChangesElsewhere(
    this._readAgain, {
    required bool Function() reading,
    this.onTv = false,
    math.Random? random,
  }) : _reading = reading,
       _random = random ?? math.Random();

  static const settles = Duration(milliseconds: 400);
  static const still = Duration(milliseconds: 1500);
  static const places = Duration(seconds: 20);
  static const spread = Duration(seconds: 5);

  @visibleForTesting
  static Stopwatch Function() stopwatch = Stopwatch.new;

  final bool onTv;
  final Future<void> Function() _readAgain;
  final bool Function() _reading;
  final math.Random _random;
  final marks = ChangeMarks();
  final _touched = stopwatch()..start();
  final _looked = stopwatch()..start();
  final _fingers = <int>{};
  Timer? _timer;
  bool _watching = false, _closed = false, _away = false, _busy = false;

  void watch() {
    if (_watching || _closed) return;
    _watching = true;
    GestureBinding.instance.pointerRouter.addGlobalRoute(_pointer);
    HardwareKeyboard.instance.addHandler(_key);
  }

  void _pointer(PointerEvent event) {
    switch (event) {
      case PointerDownEvent():
        _fingers.add(event.pointer);
      case PointerUpEvent() || PointerCancelEvent():
        _fingers.remove(event.pointer);
      case PointerHoverEvent():
        return;
    }
    _touched.reset();
  }

  bool _key(KeyEvent _) {
    _touched.reset();
    return false;
  }

  bool get _writing {
    final focused = FocusManager.instance.primaryFocus?.context;
    return focused != null &&
        focused.findAncestorStateOfType<EditableTextState>() != null;
  }

  bool get _onABook {
    bool found = false;
    void look(Element element) {
      if (found) return;
      found = switch (element.widget) {
        CoverImage() || PlainCover() || Shelved() || Poster() => true,
        _ => false,
      };
      if (!found) element.visitChildElements(look);
    }

    final light = FocusManager.instance.primaryFocus;
    if (light is! FocusScopeNode) light?.context?.visitChildElements(look);
    return found;
  }

  bool get _inTheMiddle {
    bool found = false;
    void look(Element element) {
      if (found) return;
      switch (element.widget) {
        case TickerMode(enabled: false) || Offstage(offstage: true):
          return;
        case Scrollable(axis: Axis.vertical) when element is StatefulElement:
          final state = element.state;
          if (state is ScrollableState && _down(state)) {
            found = true;
            return;
          }
      }
      element.visitChildElements(look);
    }

    WidgetsBinding.instance.rootElement?.visitChildElements(look);
    return found;
  }

  bool _down(ScrollableState list) {
    final position = list.position;
    return position.hasPixels &&
        position.hasContentDimensions &&
        position.viewportDimension >= 240 &&
        position.pixels - position.minScrollExtent >
            (onTv ? position.viewportDimension / 8 : 24);
  }

  void heard(String mark) {
    marks.heard(mark);
    _plan();
  }

  void made(String mark) => marks.made(mark);

  void _plan() {
    if (_closed || _away || _busy) return;
    final wait = switch (marks.waiting) {
      Elsewhere.nothing => null,
      Elsewhere.changed => settles,
      Elsewhere.placed => _later(places - _looked.elapsed),
      Elsewhere.restarted => settles + spread * _random.nextDouble(),
    };
    _timer?.cancel();
    _timer = wait == null ? null : Timer(wait, _try);
  }

  static Duration _later(Duration wait) => wait < settles ? settles : wait;

  void _try() {
    _timer = null;
    if (_closed || _away || marks.waiting == Elsewhere.nothing) return;
    if (_reading()) return;
    final rested = _fingers.isEmpty && _touched.elapsed >= still;
    if (!rested || _writing || _onABook || _inTheMiddle) {
      _timer = Timer(still, _try);
      return;
    }
    unawaited(now());
  }

  Future<void> now() async {
    if (_closed || _busy) return;
    _busy = true;
    _timer?.cancel();
    _timer = null;
    _looked.reset();
    marks.caughtUp();
    try {
      await _readAgain();
    } finally {
      _busy = false;
      _plan();
    }
  }

  void turned() {
    if (marks.waiting != Elsewhere.nothing || _looked.elapsed >= places) {
      unawaited(now());
    }
  }

  void stoppedReading() => _plan();

  void left() {
    _away = true;
    _timer?.cancel();
  }

  Future<void> returned() {
    _away = false;
    return now();
  }

  void close() {
    _closed = true;
    _timer?.cancel();
    if (!_watching) return;
    GestureBinding.instance.pointerRouter.removeGlobalRoute(_pointer);
    HardwareKeyboard.instance.removeHandler(_key);
  }
}
