import 'dart:async';

import 'package:flutter/foundation.dart';

import '../../../domain/stage_event.dart';
import '../../../ui/a2ui/stage_show.dart';
import '../session.dart';
import 'feed.dart';

class StageRun extends ChangeNotifier {
  StageRun(this.live) {
    live.addListener(_follow);
    _events = feed?.events.listen((event) {
      _reel.add(event);
      _follow();
    });
    _follow();
  }
  final LiveSession live;
  final show = StageShow();
  final _reel = StageReel();
  StreamSubscription<StageEvent>? _events;
  int? reading;
  StageTouch? next;
  bool opened = false;

  StageFeed? get feed => switch (live) {
    final StageFeed feed => feed,
    _ => null,
  };

  bool get asking =>
      show.ask != null &&
      live.phase != LivePhase.speaking &&
      live.phase != LivePhase.thinking;

  void _follow() {
    final feed = this.feed;
    if (feed != null) {
      final heard = feed.heard;
      if (live.phase == LivePhase.interrupted) {
        _reel.cut(heard.answer);
        reading = null;
      }
      for (final event in _reel.hear(heard)) {
        if (event.searching) {
          reading = event.looking;
        } else {
          show.apply(event);
        }
      }
    }
    if (live.phase != LivePhase.speaking) {
      if (next case final waiting?) {
        next = null;
        feed?.touched(waiting);
      }
    }
    opened |=
        show.live != null ||
        (live.reader?.text.isNotEmpty ?? false) ||
        (live.answer?.text.isNotEmpty ?? false);
    notifyListeners();
  }

  void look(int? moment) {
    show.look(moment);
    notifyListeners();
  }

  void touch(String thing, Object? value, String words) {
    final feed = this.feed;
    final picture = show.shown;
    if (feed == null || picture == null) return;
    final touch = (
      surface: picture.id,
      thing: thing,
      value: value,
      words: words,
    );
    show.answered();
    if (live.phase == LivePhase.speaking && !feed.canInterrupt) {
      next = touch;
    } else {
      feed.touched(touch);
    }
    notifyListeners();
  }

  @override
  void dispose() {
    live.removeListener(_follow);
    unawaited(_events?.cancel());
    show.dispose();
    super.dispose();
  }
}
