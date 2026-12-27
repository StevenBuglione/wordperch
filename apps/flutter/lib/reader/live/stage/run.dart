import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../../../domain/helper_suggestion.dart';
import '../../../domain/spoken_quote.dart';
import '../../../domain/stage_event.dart';
import '../../../domain/thinking.dart';
import '../../../ui/a2ui/stage_show.dart';
import '../../voice/conversation.dart';
import '../../voice/deeds.dart';
import '../../voice/live.dart';
import '../talk.dart';
import 'feed.dart';

class StageRun extends ChangeNotifier {
  StageRun(this.talk) {
    talk.addListener(_follow);
    _follow();
  }
  final LiveTalk talk;
  StageShow show = StageShow();
  StageReel _reel = StageReel();
  Conversation? _from;
  StreamSubscription<StageEvent>? _events;
  int? _reading;
  VoiceDeed? deed, _deed;
  HelperSuggestion? change, _change;
  bool _askedSince = false;
  Timer? _telling;
  StageTouch? next;
  bool opened = false, _watching = false;
  StagePicture? kept;
  static const _surely = 12;
  double _words = 0;
  int _drawn = 0;
  final said = ValueNotifier<String>('');

  StageFeed? get feed => switch (_from) {
    final StageFeed feed => feed,
    _ => null,
  };
  int? get reading => talk.state?.chapter ?? _reading;
  bool get speaking => talk.phase == LivePhase.speaking;
  LiveCaption? get reader => talk.state?.reader;
  LiveCaption? get answer => talk.answering ? talk.state?.answer : null;
  bool get hearing =>
      (reader?.text.isNotEmpty ?? false) && answer == null && !speaking;
  Thinking? get thinking {
    final asked = reader?.text.isNotEmpty ?? false;
    final works = talk.state?.working ?? false;
    return (asked || works) &&
            talk.phase == LivePhase.thinking &&
            talk.problem == null
        ? talk.state?.thinking
        : null;
  }

  bool get watching => _watching && !(thinking?.empty ?? true);

  void watch() {
    _watching = !watching;
    if (_watching) {
      opened = true;
      show.look(null);
    }
    talk.stageChanged();
  }

  bool get asking => show.ask != null && !speaking && !hearing;
  bool get wordsOnly {
    final now = feed?.heard.answer;
    return now != null &&
        answer != null &&
        show.looking == null &&
        _drawn != now &&
        !_reel.awaits(now) &&
        (!speaking || wordsIn(answer!.text) >= _surely);
  }

  bool get stopped => answer?.stopped ?? false;

  String get spoken {
    final said = answer?.text ?? '';
    if (feed?.heard case final heard?) {
      return said.substring(0, math.min(said.length, heard.at)).trimRight();
    }
    return wordsUpTo(said, _words.ceil());
  }

  void advance(double seconds) {
    if (!talk.on.value) return;
    final all = wordsIn(answer?.text ?? '');
    _words = answer == null
        ? 0
        : !speaking
        ? all.toDouble()
        : (talk.talk?.playing ?? false)
        ? math.min(all.toDouble(), _words + seconds * 3)
        : _words;
    if (!_reel.isEmpty) _cues();
    final now = spoken;
    if (now == said.value) return;
    said.value = now;
    opened |= speaking && now.length > 16;
    notifyListeners();
  }

  void _follow() {
    if (!talk.on.value) {
      if (_from != null || opened) _clear();
      return;
    }
    if (talk.talk != _from) _listen(talk.talk);
    if (stopped && feed != null) {
      _reel.cut(feed!.heard.answer);
      _reading = null;
    }
    if (thinking == null) _watching = false;
    if (!speaking) {
      if (next case final waiting?) {
        next = null;
        feed?.touched(waiting);
      }
    }
    _tell(talk.deeds?.latest);
    _suggest(talk.talk?.suggestion);
    _cues();
    opened |=
        show.live != null ||
        deed != null ||
        change != null ||
        speaking && spoken.length > 16;
    notifyListeners();
  }

  void _tell(VoiceDeed? now) {
    if (now == _deed) return;
    _deed = deed = now;
    _telling?.cancel();
    if (now == null || now.asks || now.state == DeedState.saving) return;
    _telling = Timer(const Duration(seconds: 8), () {
      deed = null;
      notifyListeners();
    });
  }

  void _suggest(HelperSuggestion? now) {
    if (now != null && now != _change) {
      _change = change = now;
      _askedSince = false;
    }
    _askedSince |= hearing;
  }

  void leaveChange() {
    if (change == null) return;
    change = null;
    notifyListeners();
  }

  void _listen(Conversation? voice) {
    unawaited(_events?.cancel());
    _from = voice;
    _reel = StageReel();
    _reading = null;
    _drawn = 0;
    _events = feed?.events.listen((event) {
      _reel.add(event);
      _follow();
    });
  }

  void _cues() {
    final heard = feed?.heard;
    if (heard == null) return;
    final due = _reel.hear(heard);
    for (final event in due) {
      if (event.searching) {
        _reading = event.looking;
      } else {
        show.apply(event);
        if (_askedSince) change = null;
        _drawn = event.answer;
      }
    }
    if (due.isEmpty) return;
    opened |= show.live != null;
    notifyListeners();
  }

  void _clear() {
    _listen(null);
    show.dispose();
    show = StageShow();
    next = null;
    _telling?.cancel();
    deed = _deed = null;
    change = _change = null;
    opened = _watching = false;
    _words = 0;
    said.value = '';
    notifyListeners();
  }

  void look(int? moment) {
    show.look(moment);
    notifyListeners();
  }

  bool get asks => feed?.canTouch ?? false;

  void touch(String thing, Object? value, String words) {
    final feed = this.feed;
    final picture = show.shown;
    if (feed == null || picture == null) return;
    if (value is! num && !feed.canTouch) return;
    final touch = (
      surface: picture.id,
      thing: thing,
      value: value,
      words: words,
    );
    show.answered();
    if (speaking && !feed.canInterrupt) {
      next = touch;
    } else {
      feed.touched(touch);
    }
    notifyListeners();
  }

  @override
  void dispose() {
    talk.removeListener(_follow);
    unawaited(_events?.cancel());
    _telling?.cancel();
    show.dispose();
    said.dispose();
    super.dispose();
  }
}
