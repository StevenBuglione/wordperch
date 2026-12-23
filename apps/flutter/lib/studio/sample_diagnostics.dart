import 'dart:convert';

import 'package:http/http.dart' as http;

import '../data/api.dart';

class SampleDiagnostics {
  static const _hour = Duration.millisecondsPerHour;
  int? _until;
  int _kept = 0;
  bool _cleared = false;
  Json? _collector;

  int get _now => DateTime.now().millisecondsSinceEpoch;

  http.Response _reply(Json body) => http.Response(
    jsonEncode(body),
    200,
    headers: {'content-type': 'application/json; charset=utf-8'},
  );

  Json get _mine => {
    'development': {'on': _until != null, 'until': _until, 'fixed': false},
    'everydayRecords': 42,
    'developmentRecords': _kept,
  };

  http.Response mine(String method, String path) {
    switch ((method, path)) {
      case ('PUT', 'me/diagnostics/development'):
        _until = _now + 24 * _hour;
        _kept = 18;
      case ('DELETE', 'me/diagnostics/development'):
        _until = null;
      case ('DELETE', 'me/diagnostics'):
        _kept = 0;
        return http.Response('', 204);
      case ('POST', 'me/diagnostics/reports'):
        return _reply({'recorded': true, 'development': _until != null});
      case ('GET', 'me/diagnostics/file'):
        return http.Response('', 200);
    }
    return _reply(_mine);
  }

  Json _problem(
    String text,
    String kind,
    double hours, {
    int count = 1,
    String? device,
    String? reader,
  }) => {
    'text': text,
    'kind': kind,
    'severity': 'error',
    'count': count,
    'first': _now - (hours * 2 * _hour).round(),
    'last': _now - (hours * _hour).round(),
    'device': device,
    'reader': reader,
  };

  Json get _server => {
    'problems': [
      if (!_cleared) ...[
        _problem(
          'Your library didn’t answer (open book) (timeout).',
          'library',
          .4,
          count: 3,
        ),
        _problem(
          'The app crashed (SIGABRT).',
          'device_crash',
          3,
          device: 'iPhone',
          reader: 'Mae',
        ),
        _problem(
          'Scrolling or an animation wasn’t smooth.',
          'device_frames',
          7,
          count: 12,
          device: 'Kitchen tablet',
          reader: 'A reader',
        ),
        _problem(
          'An AI answer ended because it took too long.',
          'turn',
          26,
          reader: 'Mae',
        ),
        _problem('The backup job failed (disk full).', 'job', 50),
      ],
    ],
    'timings': <Json>[],
    'records': _cleared ? 0 : 1840,
    'bytes': 912000,
    'paused': false,
    'developmentReaders': [if (_until != null) 'A reader'],
    'collector': _collector,
  };

  http.Response server(String method, String path, String body) {
    switch ((method, path)) {
      case ('DELETE', 'admin/diagnostics'):
        _cleared = true;
        return http.Response('', 204);
      case ('GET', 'admin/diagnostics/file'):
        return http.Response('', 200);
      case ('PUT', 'admin/diagnostics/collector'):
        final input = jsonDecode(body) as Json;
        _collector = {
          'address': input['address'],
          'hasKey': input['key'] != null,
          'sentAt': _now,
        };
      case ('DELETE', 'admin/diagnostics/collector'):
        _collector = null;
    }
    return _reply(_server);
  }
}
