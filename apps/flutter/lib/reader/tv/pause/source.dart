import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../../../domain/narration.dart';
import '../../../domain/text_anchor.dart';
import '../../front/couch/here_time.dart';
import '../../i18n/language.dart';
import '../../listen_controller.dart';
import '../../reading_session.dart';
import 'line.dart';
import 'view.dart';

typedef PausePlace = ({String text, int offset, ReadRange? word});

abstract class PauseSource {
  const PauseSource(this.r);
  final ReadingSession r;

  Listenable get changes;
  bool get paused;
  NarrationTrack get track;
  PausePlace get place;
  PauseTime time(ReaderStrings words, int place, int at);

  double share(int offset) => r.text.isEmpty ? 0 : offset / r.text.length;

  @override
  bool operator ==(Object other) =>
      other.runtimeType == runtimeType && other is PauseSource && other.r == r;
  @override
  int get hashCode => Object.hash(runtimeType, r);
}

class FocusSource extends PauseSource {
  FocusSource(super.r);
  NarrationTrack? _track;

  @override
  Listenable get changes => Listenable.merge([r, r.turns]);
  @override
  bool get paused => r.focus && !r.playing && !r.turns.active;
  @override
  NarrationTrack get track =>
      _track?.text == r.text ? _track! : _track = NarrationTrack(r.text);

  @override
  PausePlace get place => (
    text: r.text,
    offset: r.offset,
    word: switch (r.playback.place) {
      (:final start, :final end, :final text) when text == r.text => (
        start: start,
        end: end,
      ),
      _ => null,
    },
  );

  @override
  PauseTime time(ReaderStrings words, int place, int at) {
    final all = r.playback.timeLeft(preview: 0);
    final left = r.playback.timeLeft(preview: share(at));
    return (
      place: share(place),
      at: share(at),
      gone: pauseClock(all - left),
      left: words.tvPauseTimeLeft(pauseClock(left)),
    );
  }
}

class ListenSource extends PauseSource {
  ListenSource(this.player) : super(player.r);
  final ListenController player;

  @override
  Listenable get changes => Listenable.merge([player, r, r.turns]);
  @override
  bool get paused =>
      !player.canPause && player.error == null && !r.turns.active;
  @override
  NarrationTrack get track => player.track;

  @override
  PausePlace get place => (
    text: track.text,
    offset: r.offset,
    word: r.look.enabled('follow') ? player.highlight : null,
  );

  @override
  PauseTime time(ReaderStrings words, int place, int at) {
    final total = track.words.length, done = track.word(at);
    final speed = ListenController.wordsAMinute * player.rate;
    String minutes(int count) =>
        shortTime(words, count == 0 ? 0 : math.max(1, (count / speed).round()));
    return (
      place: track.fraction(place),
      at: track.fraction(at),
      gone: minutes(done),
      left: words.tvPauseTimeLeft(minutes(total - done)),
    );
  }
}
