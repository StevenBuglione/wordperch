import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../../../domain/book_outline.dart';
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
  PauseTime time(ReaderStrings words, ChapterSpan span, int place, int at);

  double share(ChapterSpan span, int offset) => span.end <= span.start
      ? 0
      : ((offset - span.start) / (span.end - span.start)).clamp(0, 1);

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
  PauseTime time(ReaderStrings words, ChapterSpan span, int place, int at) {
    Duration from(int offset) => offset >= r.text.length
        ? Duration.zero
        : r.playback.timeLeft(preview: offset / r.text.length);
    final now = from(at);
    return (
      place: share(span, place),
      at: share(span, at),
      gone: span.begins ? pauseClock(from(span.start) - now) : '',
      left: span.ends
          ? words.tvPauseTimeLeft(pauseClock(now - from(span.end)))
          : '',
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
  PauseTime time(ReaderStrings words, ChapterSpan span, int place, int at) {
    final done = track.word(at);
    final speed = ListenController.wordsAMinute * player.rate;
    String minutes(int count) =>
        shortTime(words, count <= 0 ? 0 : math.max(1, (count / speed).round()));
    return (
      place: share(span, place),
      at: share(span, at),
      gone: span.begins ? minutes(done - track.word(span.start)) : '',
      left: span.ends
          ? words.tvPauseTimeLeft(minutes(track.word(span.end) - done))
          : '',
    );
  }
}
