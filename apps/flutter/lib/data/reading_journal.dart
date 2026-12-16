import 'dart:math' as math;
import '../domain/text_anchor.dart';
import 'api.dart';
import 'progress.dart';

typedef Location = ({String href, int offset});

/// The page the reader chose is independent of ranges they actually read.
/// Serialize acks, commits and release so a timer cannot overtake a save.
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

  /// Record only an explicitly played or read range, never a position jump.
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

  /// Drain only the observations the reader actually made. A page turn
  /// or a seek to the end does not certify the skipped text.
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
      } on ApiFailure {
        /* The lease will expire. */
      }
    }
  }

  Future<void> checkDisplay(bool Function(Checkpoint) ahead) => _run(() async {
    if (!progress.api.isDisplay || conflicted || _save != null) return;
    final current = await progress.current();
    if (current == null || current.revision == revision) return;
    if (ahead(current)) {
      remote = current;
      conflicted = true;
    } else {
      revision = current.revision;
    }
  });

  Future<bool> save(Location place) => _run(() async {
    if (conflicted) return false;
    await _step();
    // Resolve a lost reply with the same key before writing a later place.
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
      if (result.moved) {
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

/// Mirrors the minimum evidence interval in ReadingEvidence.kt. The server
/// still validates timestamps, text boundaries and the lease independently.
Duration? readingDwell(String text) {
  final runs = RegExp(r'\S+').allMatches(text).length;
  if (runs == 0) return null;
  return Duration(milliseconds: 50 * math.max(runs, (text.length + 31) ~/ 32));
}
