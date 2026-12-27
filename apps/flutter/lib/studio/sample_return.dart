import 'dart:convert';

import 'package:http/http.dart' as http;
import 'package:uuid/uuid.dart';

import '../data/api.dart';
import 'sample_novel.dart';

class SampleReturn {
  SampleReturn({this.days = 43, this.writes = true});
  final int days;
  final bool writes;
  final asked = <String>[];

  static const _stop = '“Who has the other map?” she asked.';
  late final _last =
      DateTime.now().subtract(Duration(days: days)).millisecondsSinceEpoch ~/
      1000;
  late final _place = SampleNovel.near(7, _stop);
  late final novel = SampleNovel(place: {..._place, 'savedAt': _last});

  Json _from(int chapter, String words) {
    final at = SampleNovel.near(chapter - 1, words);
    final start = at['offset'] as int;
    return {
      'chapter': chapter,
      'href': at['href'],
      'start': start,
      'end': start + words.length,
      'quote': words,
    };
  }

  Json _line(String text, int chapter, String words, [String? name]) => {
    'name': ?name,
    'text': text,
    'from': [_from(chapter, words)],
  };

  Json get _stopped => {
    'href': _place['href'],
    'offset': _place['offset'],
    'chapter': 8,
  };

  Json get home => {
    'lastReadAt': _last,
    'minutesRead': 214,
    'again': false,
    'stopped': _stopped,
  };

  static const _river =
      'Only the river had changed. It was wider now, and the little bridge had gone.';
  static const _chair =
      'Someone had sat in her chair, and had been careful to put it back.';

  Json _page(String state) => {
    'lastReadAt': _last,
    'minutesRead': 214,
    'again': false,
    'place': _stopped,
    'state': state,
    'plain': {
      'lastLines': _from(8, _river),
      'highlights': [
        _from(7, 'The two maps did not match. They were never meant to.'),
      ],
      'notes': [
        {
          'text': 'So who drew the other one?',
          'from': _from(7, 'The two maps did not match.'),
        },
      ],
      'chapters': [
        {'number': 6, 'title': 'Jory'},
        {'number': 7, 'title': 'The Second Map'},
      ],
    },
    if (state == 'ready') 'told': _told,
  };

  Json get people => {
    'state': 'known',
    'people': [
      for (final (name, chapter, words) in [
        ('Mara', 8, 'She had drawn the coastline from memory so many times'),
        ('The pilot', 8, 'One was for the pilot and one was for the keeper'),
        ('Jory', 6, 'Jory was already gone.'),
      ])
        {'name': name, ..._from(chapter, words), 'here': chapter == 8}
          ..remove('chapter'),
    ],
  };

  Json get _told => {
    'short': _line(
      'The two maps don’t match, and Jory is gone.',
      7,
      'The two maps did not match.',
    ),
    'now': _line(
      'Mara is home again. The two maps don’t match, and someone has been in her kitchen.',
      8,
      _chair,
    ),
    'open': [
      _line(
        'Where did Jory go, and did he leave by himself?',
        6,
        'Jory was already gone.',
      ),
    ],
    'present': [
      _line(
        'Knows the coastline by heart',
        8,
        'She had drawn the coastline from memory so many times',
        'Mara',
      ),
      _line(
        'Has one of the two sheets, unsigned',
        8,
        'One was for the pilot and one was for the keeper',
        'The pilot',
      ),
    ],
    'ideas': false,
    'path': [
      _line(
        'Mara finds a door under the landing',
        5,
        'The water rose to the last step, and then it stopped.',
      ),
      _line('Jory leaves', 6, 'Jory was already gone.'),
      _line('The two maps don’t match', 7, 'The two maps did not match.'),
    ],
  };

  http.Response reply(String method, Json body) {
    if (method != 'POST') return _lines([_page(writes ? 'unasked' : 'none')]);
    final id = body['operationId'];
    if (body.length != 1 ||
        id is! String ||
        id != id.toLowerCase() ||
        !Uuid.isValidUUID(fromString: id)) {
      return http.Response(jsonEncode({'code': 'invalid_question'}), 422);
    }
    asked.add(id);
    return _lines(
      writes ? [_page('making'), _page('ready')] : [_page('none')],
      streamed: true,
    );
  }

  http.Response _lines(List<Json> pages, {bool streamed = false}) =>
      http.Response.bytes(
        utf8.encode(pages.map(jsonEncode).join('\n')),
        200,
        headers: {
          'content-type': streamed
              ? 'application/x-ndjson'
              : 'application/json',
        },
      );
}
