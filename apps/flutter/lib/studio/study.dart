import '../data/api.dart';
import 'sample_books.dart';
import 'sample_chapter.dart';

class SampleStudy {
  final _sessions = <String, Json>{};
  final _grades = <String, List<bool>>{};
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
    if (mode == 'progress') return {'mode': 'progress'};
    final book = fixtureBooks[index];
    final line = book.line;
    final rich = index == 0 && input['noteId'] == null;
    final first = samplePassage(line, line);
    if (mode == 'quiz') {
      final count = (input['count'] as int? ?? 3).clamp(1, 10);
      final grades = _grades.putIfAbsent(op, () => []);
      final questions = rich
          ? _questions.take(count).toList()
          : [
              {
                'kind': 'Choice',
                'prompt': 'What opens this chapter?',
                'source': 0,
                'why': line,
                'options': [line, 'A train arrived before dawn.'],
                'correct': [0],
              },
            ];
      if (request['mode'] == 'grade' &&
          request['index'] == grades.length &&
          grades.length < questions.length) {
        grades.add(
          (request['picks'] as List).firstOrNull ==
              (questions[grades.length]['correct'] as List).first,
        );
      }
      return {
        'mode': 'quiz',
        'session': op,
        'upTo': 1,
        'chapter': ?input['chapter'],
        'requested': count,
        'sources': [
          first,
          if (rich)
            for (final quote in [riverLine, ferryLine, keyLine, lampLine])
              samplePassage(line, quote),
        ],
        'results': grades,
        'questions': questions,
      };
    }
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

Json _question(
  int source,
  String prompt,
  String why,
  List<String> options,
  int right,
) => {
  'kind': 'Choice',
  'source': source,
  'prompt': prompt,
  'why': why,
  'options': options,
  'correct': [right],
};

final _questions = [
  _question(
    0,
    'What is Mara tracing on the map?',
    'She uses the lines to work out how much time she has.',
    ['Tide lines', 'Ferry routes', 'Footpaths'],
    0,
  ),
  _question(
    1,
    'What has disappeared from the crossing?',
    'The river is wider than Mara remembers. The old crossing is gone.',
    ['The ferry', 'The little bridge', 'The house'],
    1,
  ),
  _question(
    2,
    'Who looks up when Mara asks about the map?',
    'The question draws his attention from the ferry steps.',
    ['Her mother', 'A ferryman', 'Jory'],
    2,
  ),
  _question(
    3,
    'What does Mara hold close?',
    'She keeps it close on the walk down to the river.',
    ['A compass', 'The old iron key', 'A lantern'],
    1,
  ),
  _question(
    4,
    'What moves between the windows?',
    'The light moves inside the house on the far bank.',
    ['A single lamp', 'A candle', 'A shadow'],
    0,
  ),
  _question(
    0,
    'Who taught Mara how to count the hours?',
    'She remembers the method while she studies the tide lines.',
    ['Jory', 'Her mother', 'A friend'],
    1,
  ),
  _question(
    1,
    'How has the river changed?',
    'Its banks are farther apart than they were.',
    ['Narrower', 'Shallower', 'Wider'],
    2,
  ),
  _question(
    2,
    'Where is Jory?',
    'He looks up when Mara mentions another map.',
    ['The ferry steps', 'The far shore', 'The bridge'],
    0,
  ),
  _question(
    3,
    'How does the key feel?',
    'Mara notices the temperature of the iron.',
    ['Warm', 'Cold', 'Rough'],
    1,
  ),
  _question(4, 'Where is the house?', 'Mara sees the light across the water.', [
    'The village',
    'The hill',
    'The far bank',
  ], 2),
];
