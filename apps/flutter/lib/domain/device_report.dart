import 'dart:convert';
import 'dart:math';

import '../data/api/models.g.dart' show DeviceReport, DeviceReportKind;
import 'wire_values.dart';

const _alike = Duration(minutes: 1);
const _stackLines = 64, _stackLine = 400, _contentLength = 4000;

String clipped(String text, int most) {
  if (text.length <= most) return text;
  final split = (text.codeUnitAt(most - 1) & 0xfc00) == 0xd800;
  return text.substring(0, split ? most - 1 : most);
}

String? reportedContent(String? text) =>
    text == null || text.isEmpty ? null : clipped(text, _contentLength);

List<String> stackLines(StackTrace? stack) => [
  for (final line in '${stack ?? ''}'.split('\n'))
    if (line.trim() case final place
        when place.isNotEmpty && place.length <= _stackLine)
      place,
].take(_stackLines).toList();

String screenName(List<String> place, {required bool tv}) =>
    switch (place.firstOrNull ?? 'home') {
      'home' => tv ? 'tv_home' : 'home',
      'reader' => tv ? 'tv_reader' : 'reader',
      'book' || 'finished' => 'book',
      'authors' => 'author',
      'shelf' => switch (place.elementAtOrNull(1)) {
        'author' => 'author',
        'series' => 'series',
        _ => 'shelf',
      },
      'ask' => 'chat',
      'chats' => place.length > 1 ? 'chat' : 'chats',
      'note-history' ||
      'finish-note' ||
      'place-notes' ||
      'note-suggestions' => 'note',
      'export' => 'notebook',
      'debrief' => 'study',
      'settings' => switch (place.elementAtOrNull(1)) {
        'devices' => 'devices',
        'account' => 'account',
        'intelligence' || 'openrouter' => 'connections',
        _ => 'settings',
      },
      'admin' => 'server',
      'signin' => 'sign_in',
      final name => name,
    };

typedef Trace = ({String trace, String span});

class TapTrace {
  TapTrace(this._now, [Random? random]) : _random = random ?? Random();
  static const lasts = Duration(seconds: 10);
  final DateTime Function() _now;
  final Random _random;
  String? _trace;
  DateTime? _tapped;

  String _hex(int digits) {
    final out = StringBuffer();
    while (out.length < digits) {
      out.write(_random.nextInt(0x100000000).toRadixString(16).padLeft(8, '0'));
    }
    return '$out';
  }

  void tapped() {
    _trace = _hex(32);
    _tapped = _now();
  }

  Trace next() {
    final at = _tapped;
    final fresh = at != null && _now().difference(at) < lasts;
    return (trace: fresh ? _trace! : _hex(32), span: _hex(16));
  }
}

class FrameTally {
  FrameTally(this.budget);
  static const frozenAfter = Duration(milliseconds: 700);
  Duration budget;
  int shown = 0, slow = 0, frozen = 0, longest = 0;

  void add({
    required Duration build,
    required Duration raster,
    required Duration total,
  }) {
    shown++;
    if (build > budget || raster > budget) slow++;
    if (total >= frozenAfter) frozen++;
    longest = max(longest, total.inMilliseconds);
  }

  DeviceReport report(int at, String screen) => DeviceReport(
    kind: DeviceReportKind.frames,
    at: at,
    screen: screen,
    shown: shown,
    slow: slow,
    frozen: frozen,
    longestMs: longest,
  );
}

class FrameNames {
  static const _most = 600;
  final _names = <int, String>{};

  void note(int frame, String name) {
    if (_names.length >= _most) _names.remove(_names.keys.first);
    _names[frame] = name;
  }

  String? take(int frame) {
    final name = _names.remove(frame);
    _names.removeWhere((noted, _) => noted < frame);
    return name;
  }
}

class Repeats {
  Repeats(this._now, {this.perMinute = 20});
  final DateTime Function() _now;
  final int perMinute;
  final _last = <String, DateTime>{};

  bool allows(String what) {
    final now = _now();
    _last.removeWhere((_, at) => now.difference(at) >= _alike);
    if (_last.containsKey(what) || _last.length >= perMinute) return false;
    _last[what] = now;
    return true;
  }
}

typedef _Kept = ({Json entry, int size});

class ReportQueue {
  ReportQueue({this.most = 500, this.mostBytes = 256 * 1024});
  static const batchMost = 200, batchBytes = 192 * 1024;
  final int most, mostBytes;
  final _kept = <_Kept>[];
  String? _batch;
  int _inBatch = 0, _bytes = 0;

  int get length => _kept.length;
  int get bytes => _bytes;
  bool get isEmpty => _kept.isEmpty;
  Iterable<Json> get entries => _kept.map((one) => one.entry);

  void add(Json entry) {
    final size = utf8.encode(jsonEncode(entry)).length + 1;
    if (size > batchBytes) return;
    _kept.add((entry: entry, size: size));
    _bytes += size;
    while (_kept.length > most || _bytes > mostBytes) {
      _drop(max(1, _inBatch));
    }
  }

  void _drop(int count) {
    for (final one in _kept.take(count)) {
      _bytes -= one.size;
    }
    _kept.removeRange(0, min(count, _kept.length));
    _batch = null;
    _inBatch = 0;
  }

  ({String id, List<Json> entries})? batch(String Function() id) {
    if (_kept.isEmpty) return null;
    if (_batch == null) {
      var size = 0;
      _inBatch = _kept.take(batchMost).takeWhile((one) {
        return (size += one.size) <= batchBytes;
      }).length;
      _batch = id();
    }
    return (
      id: _batch!,
      entries: [for (final one in _kept.take(_inBatch)) one.entry],
    );
  }

  void settle(String id) {
    if (id == _batch) _drop(_inBatch);
  }

  void withoutContent() {
    final before = _kept.toList();
    clear();
    for (final (:entry, size: _) in before) {
      if (entry['kind'] == DeviceReportKind.action.toJson()) continue;
      add(Json.of(entry)..remove('text'));
    }
  }

  void clear() => _drop(_kept.length);

  Json toJson() => {
    'batch': _batch,
    'inBatch': _inBatch,
    'entries': [for (final one in _kept) one.entry],
  };

  void restore(Json saved) {
    final newer = _kept.toList();
    clear();
    final entries = (saved['entries'] as List).cast<Json>();
    entries.forEach(add);
    if (saved['batch'] case final String id when length == entries.length) {
      _batch = id;
      _inBatch = min(saved['inBatch'] as int, length);
    }
    for (final one in newer) {
      add(one.entry);
    }
  }
}
