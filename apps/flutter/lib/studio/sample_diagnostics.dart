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
    int id,
    String text,
    String kind,
    double hours, {
    int count = 1,
    String? device,
    String? reader,
  }) => {
    'id': id,
    'text': text,
    'kind': kind,
    'severity': 'error',
    'count': count,
    'first': _now - (hours * (count > 1 ? 2 : 1) * _hour).round(),
    'last': _now - (hours * _hour).round(),
    'device': device,
    'reader': reader,
  };

  List<Json> get _problems => [
    if (!_cleared) ...[
      _problem(
        1,
        'The app closed unexpectedly',
        'device_crash',
        .4,
        count: 3,
        device: 'iPhone',
        reader: 'Mae',
      ),
      _problem(2, 'Your library took too long', 'library', 3, count: 2),
      _problem(
        3,
        'Scrolling wasn’t smooth',
        'device_frames',
        7,
        count: 12,
        device: 'Kitchen tablet',
        reader: 'A reader',
      ),
      _problem(
        4,
        'Opening a book took too long',
        'device_book',
        22,
        device: 'iPhone',
        reader: 'Mae',
      ),
      _problem(5, 'An AI answer took too long', 'turn', 26),
      _problem(6, 'A backup didn’t finish: the disk is full', 'job', 50),
    ],
  ];

  static const _codes = {
    1: ['device_crash · SIGABRT', 'device_crash · SIGSEGV'],
    2: ['library · open_book · slow'],
    3: ['device_frames · slow'],
    4: ['device_book · slow'],
    5: ['turn · ask · out_of_time'],
    6: ['job · backup · backup_no_space'],
  };

  Json _detail(Json problem) {
    final phone = problem['device'] != null;
    final last = problem['last'] as int, codes = _codes[problem['id']]!;
    Json step(int seconds, String text, String code) => {
      'at': last - seconds * Duration.millisecondsPerSecond,
      'text': text,
      'code': code,
    };
    return {
      'problem': problem,
      'codes': [
        for (final (i, code) in codes.indexed)
          {
            'code': code,
            'count': i == 0 ? (problem['count'] as int) - codes.length + 1 : 1,
          },
      ],
      'places': [
        if (problem['kind'] == 'device_crash') ...[
          'ReaderPage.build package:wordperch/reader/page.dart:42:7',
          'StatelessElement.build package:flutter/src/widgets/framework.dart:5781:49',
        ],
      ],
      if (phone) ...{
        'appVersion': '0.1.0-204',
        'system': 'iOS 26.2',
        'model': 'iPhone17,1',
      },
      'serverVersion': '0.1.0',
      'before': [
        if (phone) ...[
          step(94, 'The app started', 'device_start · 640 ms'),
          step(61, 'A book was opened', 'device_book · reader · 820 ms'),
          step(
            12,
            'Loading a book didn’t work',
            'request · /api/v2/books/{id} · 503',
          ),
        ],
      ],
    };
  }

  Json get _server => {
    'problems': _problems,
    'timings': <Json>[],
    'records': _cleared ? 0 : 1840,
    'bytes': 912000,
    'paused': false,
    'developmentReaders': [if (_until != null) 'A reader'],
    'collector': _collector,
  };

  http.Response server(String method, String path, String body) {
    const one = 'admin/diagnostics/problems/';
    if (path.startsWith(one)) {
      final id = int.tryParse(path.substring(one.length));
      final found = _problems.where((problem) => problem['id'] == id);
      return found.isEmpty
          ? http.Response('{"error":"problem_not_found"}', 404)
          : _reply(_detail(found.first));
    }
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
