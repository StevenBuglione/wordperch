import '../data/api.dart';
import 'sample_books.dart';
import 'sample_chapter.dart';

class SampleStudy {
  final _sessions = <String, Json>{};
  Object? reply(String path, Json request, int index) {
    final op =
        (request['operationId'] ?? request['session'] ?? 'sample') as String;
    if (path.endsWith('/recap-scopes')) {
      return {
        'upTo': 1,
        'current': {'from': 1, 'to': 1, 'title': 'The crossing'},
        'people': [
          if (index == 0) ...['Mara', 'Jory'],
        ],
      };
    }
    if (path.endsWith('/intelligence/prepare')) {
      final mode = request['mode'] as String;
      _sessions[op] = request;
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
    final input = _sessions[op] ?? request;
    final mode = input['mode'];
    final book = sampleBooks[index];
    final line = book.line;
    final rich = index == 0 && input['noteId'] == null;
    final person = input['person'] as String?;
    final moments = <(String, String)>[
      (
        line,
        index == 0
            ? 'Mara measures the time left before the tide turns, following the method her mother taught her.'
            : book.summary,
      ),
      if (rich && mode == 'recap') ...[
        if (input['depth'] == 'deep' || person == 'Mara')
          (
            keyLine,
            'On her way to the water, Mara keeps a cold iron key close.',
          ),
        if (input['depth'] == 'deep')
          (
            lampLine,
            'A moving light is the only sign of life on the far bank.',
          ),
        (
          riverLine,
          'The coastline is familiar, but the crossing is not. The river has widened and the bridge is gone.',
        ),
        if (input['depth'] != 'quick' || person == 'Jory')
          (
            ferryLine,
            'When Mara asks about a second map, Jory looks up from the ferry steps. His reply has yet to come.',
          ),
      ],
    ].where((m) => person == null || m.$1.contains(person)).toList();
    return {
      'mode': mode,
      'upTo': 1,
      'chapter': ?input['chapter'],
      'person': ?person,
      'sources': [for (final m in moments) samplePassage(line, m.$1)],
      'blocks': [
        if (!rich || mode != 'recap')
          {
            'kind': 'Evidence',
            'sources': [0],
            'text': line,
          },
        for (final (i, m) in moments.indexed)
          {
            'kind': 'Meaning',
            'sources': [i],
            'text': m.$2,
          },
        if (moments.length > 1)
          {
            'kind': 'Timeline',
            'sources': [for (final i in moments.indexed) i.$1],
          },
        {
          'kind': 'Question',
          'sources': [0],
          'text': rich && person == null
              ? 'What can the map still tell Mara about the crossing?'
              : 'Which detail would you want to revisit?',
        },
      ],
    };
  }
}
