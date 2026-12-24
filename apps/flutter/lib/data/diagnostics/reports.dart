import 'dart:async';
import 'dart:convert';

import 'package:flutter/foundation.dart';

import '../../domain/device_report.dart';
import '../../domain/voice_quality.dart';
import '../api.dart';
import '../api/models.g.dart';
import '../request_watch.dart';
import 'last_run.dart';
import 'store.dart';

typedef _Owner = ({Api api, String key});

class DeviceReports implements RequestWatch {
  DeviceReports({
    required this.store,
    required this.system,
    required this.version,
    ReportQueue? queue,
    this.now = DateTime.now,
    this.idle = _always,
  }) : _queue = queue ?? ReportQueue();
  static const settles = Duration(seconds: 5), every = Duration(minutes: 3);
  static const patience = Duration(seconds: 2),
      slowRequest = Duration(seconds: 3);
  static const _apart = Duration(seconds: 12), _inARow = 3;
  static const _longestStart = Duration(seconds: 30);
  static bool _always() => true;

  static DeviceReports? of(Api api) => switch (api.watch) {
    final DeviceReports reports => reports,
    _ => null,
  };

  final ReportStore store;
  final DeviceSystem system;
  final String version;
  final DateTime Function() now;
  final bool Function() idle;
  final development = ValueNotifier(false);
  final screen = ValueNotifier('home');
  final ReportQueue _queue;
  final _opened = Stopwatch()..start();
  late final _taps = TapTrace(now);
  late final _requests = Repeats(now), _errors = Repeats(now, perMinute: 10);
  final _frames = <String, FrameTally>{};
  Duration frameBudget = const Duration(microseconds: 16667);
  LastRun? _last;
  Duration _before = Duration.zero;
  int _untaken = 0;
  _Owner? _owner;
  Timer? _timer;
  DateTime? _sent;
  Future<void>? _round;
  DateTime? _tooOld;
  bool _started = false, _unsaved = false;
  bool _held = false, _asked = false;
  String? over;
  bool Function()? focusing;
  final turns = FrameNames();
  String get _here =>
      over ??
      (screen.value == 'reader' && (focusing?.call() ?? false)
          ? 'focus'
          : screen.value);

  int get waiting => _queue.length;
  bool get _unsupported => switch (_tooOld) {
    final since? => now().difference(since) < const Duration(days: 1),
    null => false,
  };

  void _add(DeviceReport report) {
    if (_unsupported) return;
    _queue.add(report.toJson());
    _unsaved = true;
  }

  int get _at => now().millisecondsSinceEpoch;

  void failed(Object error, StackTrace? stack) {
    final type = '${error.runtimeType}';
    final lines = stackLines(stack);
    if (!_errors.allows('$type ${lines.firstOrNull}')) return;
    final trace = _taps.next();
    _add(
      DeviceReport(
        kind: DeviceReportKind.error,
        at: _at,
        trace: trace.trace,
        screen: _here,
        errorType: clipped(type, 120),
        stack: lines,
        text: development.value ? reportedContent('$error') : null,
      ),
    );
  }

  void framed({
    required Duration build,
    required Duration raster,
    required Duration total,
    int frame = -1,
  }) {
    final turn = turns.take(frame);
    if (_unsupported) return;
    for (final name in [if (turn == null) _here else 'reader', ?turn]) {
      (_frames[name] ??= FrameTally(
        frameBudget,
      )).add(build: build, raster: raster, total: total);
    }
  }

  void started() {
    if (_started) return;
    _started = true;
    _add(
      DeviceReport(
        kind: DeviceReportKind.start,
        at: _at,
        screen: _here,
        durationMs: (_opened.elapsed + _before).inMilliseconds,
      ),
    );
  }

  void bookOpened(Duration took) => _add(
    DeviceReport(
      kind: DeviceReportKind.bookOpen,
      at: _at,
      screen: _here,
      durationMs: took.inMilliseconds,
    ),
  );

  void talked(VoiceQuality quality, int moves) => _add(
    DeviceReport(
      kind: DeviceReportKind.voice,
      at: _at,
      screen: 'live_voice',
      connectMs: quality.connected,
      firstSoundMs: quality.firstSound,
      dropouts: quality.dropouts,
      routeChanges: moves,
    ),
  );

  void did(
    DeviceActionKind action, {
    String? target,
    String? book,
    String? text,
    Trace? trace,
  }) {
    if (!development.value) return;
    final about = trace ?? _taps.next();
    _add(
      DeviceReport(
        kind: DeviceReportKind.action,
        at: _at,
        trace: about.trace,
        span: about.span,
        screen: _here,
        action: action,
        target: target == null ? null : clipped(target, 80),
        book: book == null || book.length > 64 ? null : book,
        text: reportedContent(text),
      ),
    );
  }

  void tapped() => _taps.tapped();

  void shows(String name, {String? book}) {
    if (screen.value == name) return;
    did(DeviceActionKind.closed);
    screen.value = name;
    did(DeviceActionKind.opened, book: book);
  }

  @override
  Trace trace() => _taps.next();

  static const _reporting = {
    Operation.reportDiagnostics,
    Operation.displayReportDiagnostics,
  };
  static const _searches = {
    Operation.readerSearch,
    Operation.displaySearch,
    Operation.getNotesSearch,
  };

  @override
  void asked(Operation op, Map<String, String> query, Trace trace) {
    if (!_searches.contains(op)) return;
    did(DeviceActionKind.searched, text: query['q'], trace: trace);
  }

  @override
  void answered(
    Operation op,
    Trace trace,
    Duration took, {
    int? status,
    bool waits = false,
  }) {
    if (_reporting.contains(op)) return;
    final broken = status == null || status >= 500;
    if (!broken && (waits || took < slowRequest)) return;
    if (!_requests.allows('${op.name} ${broken ? status : 'slow'}')) return;
    _add(
      DeviceReport(
        kind: DeviceReportKind.request,
        at: _at,
        trace: trace.trace,
        span: trace.span,
        screen: _here,
        route: op.path,
        status: status != null && (status < 100 || status > 599)
            ? null
            : status,
        durationMs: took.inMilliseconds,
      ),
    );
  }

  Future<void> findLastRun() async {
    try {
      final last = _last = await system.lastRun();
      if (last == null) return;
      final before = (last.sinceStart ?? Duration.zero) - _opened.elapsed;
      if (!_started && !before.isNegative && before < _longestStart) {
        _before = before;
      }
      for (final one in last.reports.skip(_untaken)) {
        _add(DeviceReport.fromJson(one));
      }
      _untaken = last.reports.length;
    } on Object catch (_) {}
  }

  Future<void> signedIn(Api api, String key) async {
    final before = _owner;
    if (before?.key == key) {
      _owner = (api: api, key: key);
      return;
    }
    if (before != null) {
      await save();
      _queue.clear();
    }
    _owner = (api: api, key: key);
    development.value = false;
    try {
      if (await store.read(key) case final saved?) {
        if (_owner?.key == key) _queue.restore(jsonDecode(saved) as Json);
      }
    } on Object catch (_) {
      await _write(key, null);
    }
    if (_owner?.key == key) _next(settles);
  }

  Future<void> signedOut() async {
    final key = _owner?.key;
    _owner = null;
    _timer?.cancel();
    development.value = false;
    _queue.clear();
    _frames.clear();
    if (key != null) await _write(key, null);
  }

  Future<void> forget() async {
    _queue.clear();
    if (_owner?.key case final key?) await _write(key, null);
  }

  Future<void> erase(String key) => _write(key, null);

  void developing({required bool on}) {
    if (development.value && !on) {
      _queue.withoutContent();
      _unsaved = true;
    }
    development.value = on;
  }

  void _next(Duration wait) {
    _timer?.cancel();
    if (_owner == null || _unsupported || _held) return;
    _timer = Timer(wait, () => unawaited(_whenIdle()));
  }

  Future<void> _whenIdle() async {
    if (!idle()) return _next(patience);
    await send();
    _next(every);
  }

  void resumed() {
    _held = false;
    _next(settles);
  }

  Future<void> leaving() async {
    _held = true;
    _timer?.cancel();
    await send();
    await save();
  }

  Future<bool> _write(String key, String? saved) async {
    try {
      await store.write(key, saved);
      return true;
    } on Object catch (_) {
      return false;
    }
  }

  void _count() {
    final at = _at;
    for (final MapEntry(key: name, value: tally) in _frames.entries) {
      _add(tally.report(at, name));
    }
    _frames.clear();
  }

  Future<void> save() async {
    _count();
    final key = _owner?.key;
    if (key == null || !_unsaved) return;
    _unsaved = false;
    final count = _untaken;
    final written = await _write(
      key,
      _queue.isEmpty ? null : jsonEncode(_queue.toJson()),
    );
    if (!written) {
      _unsaved = true;
    } else if (count > 0) {
      _untaken -= count;
      try {
        await system.taken(count);
      } on Object catch (_) {}
    }
  }

  Future<void> send() => _round ??= _send().whenComplete(() => _round = null);

  Future<void> _send() async {
    final owner = _owner;
    if (owner == null || _unsupported) return;
    final last = _sent;
    for (var i = 0; i < _inARow; i++) {
      final batch = _batch(first: i == 0);
      await save();
      if (batch == null || _owner != owner) return;
      if (last != null && now().difference(last) < _apart) return;
      _sent = now();
      if (!await _deliver(owner, batch)) return;
      if (_queue.length < ReportQueue.batchMost) break;
      if (!_held && !idle()) break;
    }
    await save();
  }

  ({String id, List<Json> entries})? _batch({required bool first}) {
    _count();
    final batch = _queue.batch(operationId);
    if (batch != null) _unsaved = true;
    if (batch != null || !first || _asked) return batch;
    return (id: operationId(), entries: const []);
  }

  Future<bool> _deliver(
    _Owner owner,
    ({String id, List<Json> entries}) batch,
  ) async {
    final Reply reply;
    try {
      reply = await owner.api.call(
        Operation.reportDiagnostics,
        body: {
          'batch': batch.id,
          'app': DeviceReportApp(
            platform: system.platform,
            version: version,
            system: _last?.system,
            model: _last?.model,
          ).toJson(),
          'entries': batch.entries,
        },
        allow: const {400, 401, 403, 404, 405, 413, 422, 429},
        requestTimeout: const Duration(seconds: 20),
      );
    } on Object catch (_) {
      return false;
    }
    if (_owner != owner) return false;
    switch (reply.status) {
      case 404 || 405:
        _tooOld = now();
        _timer?.cancel();
        await forget();
        return false;
      case 401 || 403 || 429:
        return false;
      case >= 200 && < 300:
        _queue.settle(batch.id);
        _asked = true;
        try {
          developing(on: DeviceReportsTaken.fromJson(reply.object).development);
        } on Object catch (_) {}
      default:
        _queue.settle(batch.id);
    }
    _unsaved = true;
    return true;
  }

  void dispose() {
    _held = true;
    _timer?.cancel();
    development.dispose();
    screen.dispose();
  }
}
