import 'dart:async';

import 'package:flutter/services.dart';

import '../../domain/screen_rest.dart';
import '../awake.dart';
import '../listening/heard_book.dart';
import 'dock.dart';

class HeardDock implements DockedOnTv {
  HeardDock(this.book, this.awake) {
    HardwareKeyboard.instance.addHandler(_key);
    book.addListener(_sounds);
    _sounds();
  }
  final HeardBook book;
  final ScreenAwake? awake;
  bool _plays = false;

  void _sounds() {
    final plays = book.canPause;
    if (plays == _plays) return;
    _plays = plays;
    awake?.need(this, plays ? ScreenNeed.throughout : null);
    if (!plays) unawaited(book.save().catchError((Object _) => false));
  }

  bool _key(KeyEvent event) {
    final run = switch (event.logicalKey) {
      LogicalKeyboardKey.mediaPlayPause => book.toggle,
      LogicalKeyboardKey.mediaPlay =>
        () => book.canPause ? null : book.toggle(),
      LogicalKeyboardKey.mediaPause ||
      LogicalKeyboardKey.mediaStop => book.pause,
      LogicalKeyboardKey.mediaRewind ||
      LogicalKeyboardKey.mediaTrackPrevious => () => book.skip(-1),
      LogicalKeyboardKey.mediaFastForward ||
      LogicalKeyboardKey.mediaTrackNext => () => book.skip(1),
      _ => null,
    };
    if (run == null) return false;
    if (event is KeyDownEvent) run();
    return true;
  }

  @override
  void dispose() {
    HardwareKeyboard.instance.removeHandler(_key);
    book.removeListener(_sounds);
    awake?.need(this, null);
  }
}
