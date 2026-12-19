import '../catalog/sample_books.dart';
import '../data/api.dart';

class SampleStudy {
  final _sessions = <String, String>{};
  final _grades = <bool>[];
  Object? reply(String path, Json request, int index) {
    final op = request['operationId'] as String? ?? 'sample';
    if (path.endsWith('/recap-scopes')) {
      return {
        'upTo': 1,
        'current': {'from': 1, 'to': 1},
        'people': ['Mara', 'Jory'],
      };
    }
    if (path.endsWith('/intelligence/prepare')) {
      final mode = request['mode'] as String;
      _sessions[op] = mode;
      if (mode == 'quiz') _grades.clear();
      return {
        'operationId': op,
        'preparationId': 'review-$op',
        'task': mode,
        'throughChapter': 1,
        'destination': 'source',
        'recipient': 'WordPerch',
        'billing': 'none',
      };
    }
    if (!path.endsWith('/intelligence/run') &&
        !path.endsWith('/intelligence/restore') &&
        !path.endsWith('/study')) {
      return null;
    }
    final mode = _sessions[op] ?? request['mode'];
    if (mode == 'progress') return {'mode': 'progress'};
    final quote = fixtureBooks[index].line;
    const start = 'The crossing\n\n';
    final source = {
      'chapter': 1,
      'href': 'a',
      'start': start.length,
      'end': start.length + quote.length,
      'quote': quote,
      'names': [if (index == 0) 'Mara'],
    };
    if (mode == 'grade') {
      _grades.add((request['picks'] as List).firstOrNull == 0);
    }
    if (mode == 'quiz' || mode == 'grade') {
      return {
        'mode': 'quiz',
        'session': 'review',
        'upTo': 1,
        'sources': [source],
        'results': _grades,
        'questions': [
          {
            'kind': 'Choice',
            'prompt': 'What opens this chapter?',
            'why': quote,
            'source': 0,
            'options': [quote, 'A train arrived before dawn.'],
            'correct': [0],
          },
        ],
      };
    }
    return {
      'mode': mode,
      'upTo': 1,
      'sources': [source],
      'blocks': [
        {
          'kind': 'Evidence',
          'sources': [0],
          'text': quote,
        },
        {
          'kind': 'Meaning',
          'sources': [0],
          'text': index == 0
              ? 'Mara knows the old map by heart, but the river has changed and the bridge is gone.'
              : fixtureBooks[index].summary,
        },
        {
          'kind': 'Question',
          'sources': [0],
          'text': 'Which detail would you want to revisit?',
        },
      ],
    };
  }
}
