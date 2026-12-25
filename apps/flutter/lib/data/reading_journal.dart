import 'dart:math' as math;

import '../domain/text_anchor.dart';
import 'api.dart';
import 'progress.dart';

typedef Location = ({String href, int offset});

class ReadingJournal {
  ReadingJournal(this.progress, this.initial, {Duration Function()? clock})
    : _clock = clock ?? _elapsed,
      revision = initial?.revision ?? 0;
  static final _time = Stopwatch()..start();
  static Duration _elapsed() => _time.elapsed;
  final Duration Function() _clock;
  Duration _since = Duration.zero;
  final Progress progress;
  final Checkpoint? initial;
  Checkpoint? saved;
  int revision;
  bool conflicted = false;
  Checkpoint? remote;
  bool get placeIsEstimate => progress.estimate && saved == null;
  Future<void> _queue = Future.value();
  Writer? _writer;
  String? _href;
  int _accepted = 0, _observed = 0;
  int? _pending;
  String _source = '';
  ({Location place, String key})? _save;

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

  Future<Checkpoint?> elsewhere() async {
    if (conflicted) return remote;
    final current = await progress.current();
    return current == null || current.revision <= revision ? null : current;
  }

  void take(Checkpoint place) {
    remote = place;
    conflicted = true;
  }

  Future<Checkpoint?> newer() => _run(() async {
    if (!progress.api.isDisplay || conflicted || _save != null) return null;
    final current = await progress.current();
    return current == null || current.revision == revision ? null : current;
  });

  Future<bool> save(Location place) => _run(() async {
    if (conflicted) return false;
    await _step();
    while (true) {
      final attempt = _save ??= (place: place, key: operationId());
      final result = await progress.save(
        href: attempt.place.href,
        offset: attempt.place.offset,
        revision: revision,
        key: attempt.key,
      );
      _save = null;
      await _release();
      final arrived =
          progress.api.isDisplay &&
          result.current?.href == attempt.place.href &&
          result.current?.offset == attempt.place.offset;
      if (result.moved && !arrived) {
        conflicted = true;
        remote = result.current;
        return false;
      }
      saved = result.current;
      revision = result.current!.revision;
      if (attempt.place == place) return true;
    }
  });
  void acceptRevision() {
    if (!conflicted) return;
    revision = remote?.revision ?? 0;
    remote = null;
    conflicted = false;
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
