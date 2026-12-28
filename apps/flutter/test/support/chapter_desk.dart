import 'dart:convert';

import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/admin/correct_chapters.dart';

import 'audiobook.dart';
import 'phone_pages.dart';

class ChapterDesk {
  final recording = AudiobookServer();
  final sent = <Json>[];
  final before = <List<Json>>[];
  bool elsewhere = false;

  Json get _shown => {
    'version': recording.version,
    'revision': before.length,
    'chapters': recording.chapters,
  };

  Future<http.Response?> answer(http.BaseRequest request) async {
    final path = request.url.path;
    if (!path.contains('/audiobooks/')) return null;
    if (!path.endsWith('/admin/audiobooks/night-ferry/chapters')) {
      return recording.answer(request as http.Request);
    }
    if (request.method == 'GET') return _said(_shown);
    final asked = jsonDecode((request as http.Request).body) as Json;
    sent.add(asked);
    if (elsewhere) {
      elsewhere = false;
      _change([...recording.chapters]..[0] = chapter(0, 0, title: 'Quay'));
      return _said({'code': 'audiobook_changed'}, 409);
    }
    if (asked['kind'] == 'undo') {
      recording.chapters = before.removeLast();
      return _said(_shown);
    }
    final now = [...recording.chapters], at = asked['chapter'] as int;
    switch (asked['kind']) {
      case 'title':
        now[at] = {...now[at], 'title': asked['title']};
      case 'start':
        now[at] = {...now[at], 'startMs': asked['startMs']};
      case 'remove':
        now.removeAt(at);
    }
    _change(now);
    return _said(_shown);
  }

  void _change(List<Json> now) {
    before.add(recording.chapters);
    recording.chapters = now;
  }

  static http.Response _said(Json body, [int status = 200]) => http.Response(
    jsonEncode(body),
    status,
    headers: {'content-type': 'application/json; charset=utf-8'},
  );
}

final chapterPages = [
  PhonePage(
    'The chapters of a recording',
    (tour) => tour.prefer(CorrectChapters(tour.session, 'night-ferry')),
    replies: {'*': _long().answer},
    admin: true,
  ),
];

ChapterDesk _long() =>
    ChapterDesk()
      .._change([for (var i = 0; i < 30; i++) chapter(i ~/ 15, i % 15 * 2000)]);
