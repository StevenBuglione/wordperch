import 'dart:math' as math;

import '../domain/text_anchor.dart';
import 'api.dart';
import 'asked_place.dart';
import 'progress.dart';
import 'which_reading.dart';

typedef Location = ({String href, int offset});

class ReadingJournal {
  ReadingJournal(
    this.progress,
    this.initial, {
    this.first,
    WhichReading? reading,
    AskedPlace? asked,
    Duration Function()? clock,
  }) : _save = asked,
       _clock = clock ?? _elapsed,
       reading = reading ?? (known: progress.began, begins: false),
       revision = initial?.revision ?? 0;
  static final _time = Stopwatch()..start();
  static Duration _elapsed() => _time.elapsed;
  final Duration Function() _clock;
  Duration _since = Duration.zero;
  final Progress progress;
  final Checkpoint? initial;
  final String? first;
  Checkpoint? saved;
  int revision;
  WhichReading reading;
  bool conflicted = false;
  Checkpoint? remote;
  bool get placeIsEstimate => progress.estimate && saved == null;
  Future<void> _queue = Future.value();
  Writer? _writer;
  String? _href;
  int _accepted = 0, _observed = 0;
  int? _pending;
  String _source = '';
  AskedPlace? _save;
  AskedPlace? get asked => _save;

  Future<T> _run<T>(Future<T> Function() f) {
    final result = _queue.then((_) => f());
    _queue = result.then<void>((_) {}, onError: (Object _) {});
    return result;
  }

  Future<void> observe(String href, String text, int start, int end) => _run(
    () async {
      if (conflicted || end <= start || !validOffsets(text, start, end)) return;
      if (href != _href || start > _observed || end <= _accepted) {
        await _release();
        _href = href;
        _source = text;
        _accepted = start;
        _observed = start;
      }
      _observed = math.max(end, _observed);
      if (_writer == null) await _step();
    },
  );

  Future<bool> flush(String chapter) => _run(() async {
    if (conflicted) return false;
    if (_href != chapter || _accepted >= _observed) return true;
    await _step();
    return _href != chapter || _accepted >= _observed;
  });

  Future<void> step() => _run(_step);
  Future<void> _step() async {
    final href = _href;
    if (conflicted || href == null || _accepted >= _observed) return;
    try {
      final current = _writer;
      if (current == null) {
        final started = await progress.start(href, _accepted, revision);
        if (started.end != _accepted) {
          await started.stop();
          return;
        }
        _writer = started;
        _since = _clock();
        return;
      }
      var target = math.min(_accepted + 2000, _observed);
      if (!validOffsets(_source, _accepted, target)) target--;
      final next = _pending ?? target;
      final dwell = readingDwell(_source.substring(_accepted, next));
      if (dwell == null || _clock() - _since < dwell) return;
      _pending = next;
      await current.confirm(next);
      _pending = null;
      _accepted = next;
      _since = _clock();
    } on ApiFailure catch (e) {
      if (e.unavailable || e.code == 'reading_batch_too_early') return;
      _writer = null;
      _pending = null;
      if (e.code == 'invalid_anchor' || e.signedOut) _href = null;
    }
  }

  Future<void> _release() async {
    final writer = _writer;
    _writer = null;
    _pending = null;
    if (writer != null) {
      try {
        await writer.stop();
      } on ApiFailure catch (_) {}
    }
  }

  bool get begun => reading.isOver(progress.began, revision: revision);
  void begin() => reading = reading.begun;

  Checkpoint? _there(Checkpoint? current) => switch ((current, first)) {
    (null, final first?) when begun => (
      href: first,
      offset: 0,
      revision: 0,
      device: null,
      at: null,
    ),
    _ => current,
  };

  Future<Checkpoint?> elsewhere() async {
    if (conflicted) return remote;
    final there = _there(await progress.current());
    return there != null && (begun || there.revision > revision) ? there : null;
  }

  void take(Checkpoint place) {
    remote = place;
    conflicted = true;
  }

  Future<Checkpoint?> newer() => _run(() async {
    if (!progress.api.isDisplay || conflicted || _save != null) return null;
    final there = _there(await progress.current());
    return there != null && (begun || there.revision != revision)
        ? there
        : null;
  });

  AskedPlace _asks(Location place, {required bool begins}) => (
    key: operationId(),
    href: place.href,
    offset: place.offset,
    begins: begins,
  );

  Future<bool> save(Location place) {
    final begins = reading.begins;
    if (!conflicted) _save ??= _asks(place, begins: begins);
    return _run(() => _saveNow(place, begins: begins));
  }

  Future<bool> _saveNow(Location place, {required bool begins}) async {
    if (conflicted) return false;
    await _step();
    while (true) {
      final attempt = _save ??= _asks(place, begins: begins && reading.begins);
      final result = await progress.save(
        href: attempt.href,
        offset: attempt.offset,
        revision: revision,
        key: attempt.key,
        reading: (known: reading.known, begins: attempt.begins),
      );
      _save = null;
      await _release();
      final there = result.current;
      final arrived =
          progress.api.isDisplay &&
          there?.href == attempt.href &&
          there?.offset == attempt.offset;
      final follows = begins && reading.begins && !attempt.begins;
      if (result.moved && !arrived) {
        if (follows && !begun) {
          revision = there?.revision ?? 0;
          reading = reading.joining(progress.began);
          continue;
        }
        conflicted = true;
        remote = _there(there);
        return false;
      }
      saved = there;
      revision = there!.revision;
      reading = reading.after(
        progress.began,
        revision: revision,
        begins: attempt.begins,
      );
      final at = (href: attempt.href, offset: attempt.offset);
      if (at == place && !follows) return true;
    }
  }

  void acceptRevision() {
    if (!conflicted) return;
    revision = remote?.revision ?? 0;
    reading = reading.joining(progress.began);
    remote = null;
    conflicted = false;
    _save = null;
    _href = null;
  }

  Future<void> close() => _run(() async {
    await _step();
    await _release();
    _href = null;
  });
}

Duration? readingDwell(String text) {
  final runs = RegExp(r'\S+').allMatches(text).length;
  if (runs == 0) return null;
  return Duration(milliseconds: 50 * math.max(runs, (text.length + 31) ~/ 32));
}
