import 'dart:math' as math;

import 'package:flutter/foundation.dart';

import '../../../domain/chapter_span.dart';
import '../../../domain/focus_line.dart';
import '../../../domain/narration.dart';
import '../../../domain/reading_pace.dart';
import '../../../domain/text_anchor.dart';
import '../../chapter_reading.dart';
import '../../front/couch/here_time.dart';
import '../../i18n/language.dart';
import '../../listen_controller.dart';
import '../../reading_session.dart';
import 'line.dart';
import 'view.dart';

typedef PausePlace = ({String text, int offset, ReadRange? word});
typedef PauseRun = ({
  int section,
  NarrationTrack track,
  int step,
  int from,
  int count,
});

abstract class PauseSource extends ChangeNotifier {
  PauseSource(this.r);
  final ReadingSession r;
  final _near = <int, NarrationTrack>{};
  bool _looking = false;
  int? _failed;

  static const _files = 12;

  Listenable get changes;
  bool get paused;
  NarrationTrack get track;
  PausePlace get place;
  Duration measure(int section, NarrationTrack track, int from, int to);
  String said(ReaderStrings words, Duration time);

  ChapterSpan get span => r.chapterSpan;
  SpanPlace get here => (section: r.section, unit: place.offset);

  NarrationTrack? _trackOf(int section) =>
      section == r.section ? track : _near[section];

  Iterable<SpanPart> get _parts =>
      span.parts.where((part) => part.count > 0 || part.section == r.section);

  int? get _missing {
    if (!r.chapters.known) return null;
    int away(SpanPart part) => (part.section - r.section).abs();
    final missing =
        _parts
            .where((part) => _trackOf(part.section) == null)
            .where((part) => away(part) <= _files)
            .toList()
          ..sort((a, b) => away(a).compareTo(away(b)));
    return missing.firstOrNull?.section;
  }

  Future<void> reach({bool again = false}) async {
    if (again) _failed = null;
    if (_looking || _failed == r.section || _missing == null) return;
    _looking = true;
    final at = r.section;
    try {
      for (var next = _missing; next != null; next = _missing) {
        final section = next;
        final (text, _) = await r.peek(section);
        if (r.closed) return;
        final kept = {for (final part in _parts) part.section};
        _near
          ..removeWhere((section, _) => !kept.contains(section))
          ..[section] = NarrationTrack(text);
        notifyListeners();
      }
    } on Object catch (_) {
      _failed = at;
    } finally {
      _looking = false;
    }
  }

  List<PauseRun> get runs {
    final parts = _parts.toList();
    final at = parts.indexWhere((part) => part.section == r.section);
    if (at < 0 || track.sentences.isEmpty) return const [];
    ({int from, int count}) sentences(SpanPart part, NarrationTrack track) {
      final from = track.sentence(part.first);
      final end = track.sentence(part.first + part.count);
      return (from: from, count: math.max(0, end - from));
    }

    final own = sentences(parts[at], track);
    final last = track.sentences.length - 1;
    final from = own.from.clamp(0, last), count = math.max(1, own.count);
    final found = [
      (
        section: r.section,
        track: track,
        step: from,
        from: from,
        count: math.min(count, last + 1 - from),
      ),
    ];
    for (final part in parts.skip(at + 1)) {
      final track = _trackOf(part.section);
      if (track == null) break;
      final (:from, :count) = sentences(part, track);
      final before = found.last;
      found.add((
        section: part.section,
        track: track,
        step: before.step + before.count,
        from: from,
        count: count,
      ));
    }
    for (final part in parts.take(at).toList().reversed) {
      final track = _trackOf(part.section);
      if (track == null) break;
      final (:from, :count) = sentences(part, track);
      found.insert(0, (
        section: part.section,
        track: track,
        step: found.first.step - count,
        from: from,
        count: count,
      ));
    }
    return found;
  }

  ({PauseRun run, int index})? sentence(int step) {
    for (final run in runs) {
      final into = step - run.step;
      if (into >= 0 && into < run.count) {
        return (run: run, index: run.from + into);
      }
    }
    return null;
  }

  int? stepAt(int section, int offset) {
    for (final run in runs) {
      if (run.section != section) continue;
      final into = run.track.sentence(offset) - run.from;
      return into < 0 || into >= run.count ? null : run.step + into;
    }
    return null;
  }

  Duration? _measured(SpanPart part, int from, int to) =>
      switch (_trackOf(part.section)) {
        final track? => measure(part.section, track, from, to),
        null => null,
      };

  Duration? _sum(Iterable<Duration?> times) {
    var sum = Duration.zero;
    for (final time in times) {
      if (time == null) return null;
      sum += time;
    }
    return r.chapters.known && track.sentences.isNotEmpty ? sum : null;
  }

  Duration? gone(SpanPlace at) => _sum([
    for (final part in _parts)
      if (part.section <= at.section)
        _measured(
          part,
          part.first,
          part.section == at.section ? at.unit : part.first + part.count,
        ),
  ]);

  Duration? left(SpanPlace at) => _sum([
    for (final part in _parts)
      if (part.section >= at.section)
        _measured(
          part,
          part.section == at.section ? at.unit : part.first,
          part.first + part.count,
        ),
  ]);

  double share(SpanPlace at) =>
      r.chapters.settled ? span.share(at.section, at.unit) : 0;

  PauseTime time(ReaderStrings words, SpanPlace place, SpanPlace at) => (
    place: share(place),
    at: share(at),
    gone: switch (gone(at)) {
      final time? => said(words, time),
      null => '',
    },
    left: switch (left(at)) {
      final time? => words.tvPauseTimeLeft(said(words, time)),
      null => '',
    },
  );
}

class FocusSource extends PauseSource {
  FocusSource(super.r);
  NarrationTrack? _track;
  final _lines = Expando<FocusLine>();

  @override
  Listenable get changes => Listenable.merge([r, r.turns, this]);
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
  Duration measure(int section, NarrationTrack track, int from, int to) {
    final line = section == r.section
        ? null
        : _lines[track] ??= FocusLine(track.text);
    Duration after(int offset) => offset >= track.text.length
        ? Duration.zero
        : r.playback.timeFrom(offset, line);
    return after(from) - after(to);
  }

  @override
  String said(ReaderStrings words, Duration time) => pauseClock(time);
}

class ListenSource extends PauseSource {
  ListenSource(this.player) : super(player.r);
  final ListenController player;

  @override
  Listenable get changes => Listenable.merge([player, r, r.turns, this]);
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
  Duration measure(int section, NarrationTrack track, int from, int to) =>
      Duration(
        milliseconds:
            ((track.word(to) - track.word(from)) *
                    60000 /
                    (ListenController.wordsAMinute * player.rate))
                .round(),
      );

  @override
  String said(ReaderStrings words, Duration time) => shortTime(
    words,
    time <= Duration.zero ? 0 : ReadingPace.told(time.inSeconds / 60),
  );
}
