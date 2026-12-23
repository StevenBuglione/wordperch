import 'dart:async';

import 'agent.dart';
import 'dracula.dart';
import 'scenes.dart';
import 'story_data.dart';
import 'studio_scene.dart';
import 'world_kit.dart';
import 'world_mystery_data.dart';
import 'world_voice_data.dart';

Future<void> _table(MockAgent agent) async {
  void offer(bool sorted) => agent.put(worldPage, '/items', [
    'What belongs together?',
    sorted ? 'Spread them out' : 'Sort by date',
    'Clear the string',
  ]);
  final tied = <String>[];
  listen(agent, (said) {
    if (said.contains('date') || said.contains('spread')) {
      final sorted = said.contains('date');
      agent.put(worldPage, '/sorted', sorted);
      offer(sorted);
    } else if (said.contains('clear')) {
      tied.clear();
      agent.put(worldPage, '/tied', <String>[]);
    } else {
      final next = caseLinks
          .map((l) => '${l['a']} ${l['b']}')
          .where((l) => !tied.contains(l))
          .firstOrNull;
      if (next == null) return;
      tied.add(next);
      agent.put(worldPage, '/tied', [...tied]);
    }
  });
  final reshape = agent.onAction!;
  agent.onAction = (name, context) {
    if (name == 'tie') {
      final now = context['tied'];
      if (now is List) {
        tied
          ..clear()
          ..addAll(now.whereType<String>());
      }
    } else {
      reshape(name, context);
    }
  };
  agent.open(
    worldPage,
    [
      worldRoot(['table'], dock: ['ask']),
      part('table', 'CaseTable', {
        'papers': casePapers,
        'links': caseLinks,
        'sorted': at('/sorted'),
        'tied': at('/tied'),
        'onTie': event('tie', {'tied': at('/tied')}),
      }),
      worldAsk(hint: 'Ask about the evidence'),
    ],
    {'sorted': false, 'tied': <String>[], 'said': '', 'items': <String>[]},
  );
  offer(false);
}

Future<void> _knows(MockAgent agent) async {
  agent.open(
    worldPage,
    [
      worldRoot(['title', 'candles'], dock: ['scrubber']),
      worldTitle('Who knows what?'),
      part('candles', 'Candles', {
        'people': secretPeople,
        'secrets': secrets,
        'chapter': at('/chapter'),
        'secret': at('/secret'),
      }),
      Scenes.scrubber(),
    ],
    {'chapter': 7, 'place': draculaPlace, 'names': draculaNames, 'secret': 0},
  );
  for (var c = 8; c <= draculaPlace; c++) {
    if (!await agent.wait(650)) return;
    agent.put(worldPage, '/chapter', c);
  }
}

Future<void> _eyes(MockAgent agent) async => agent.open(
  worldPage,
  [
    part('root', 'OtherEyes', {
      'views': oneOf(eyesViews, eyesViewsTwo),
      'at': at('/at'),
    }),
  ],
  {'at': 0},
);

Future<void> _character(MockAgent agent) async {
  final pen = oneOf(minaPen, crusoePen);
  final answers = (pen['answers']! as List<Object?>)
      .cast<Map<String, Object?>>();
  Future<void> say(Map<String, Object?> reply) async {
    agent.put(worldPage, '/asked', reply['asked']);
    agent.put(worldPage, '/thinking', true);
    if (!await agent.wait(1900)) return;
    agent.put(worldPage, '/answer', reply['answer']);
    agent.put(worldPage, '/source', reply['source']);
    agent.put(worldPage, '/thinking', false);
  }

  listen(
    agent,
    (said) => unawaited(
      say(
        answers.firstWhere(
          (a) => (a['words']! as List<String>).any(said.contains),
          orElse: () => answers.last,
        ),
      ),
    ),
  );
  agent.open(
    worldPage,
    [
      worldRoot(
        ['pen'],
        dock: ['ask'],
        cover: oneOf(draculaCover, 'paint:Robinson Crusoe|Daniel Defoe|gold'),
      ),
      part('pen', 'PenFriend', {
        for (final key in ['name', 'limit', 'scene']) key: pen[key],
        for (final key in ['asked', 'answer', 'source', 'thinking'])
          key: at('/$key'),
      }),
      worldAsk(hint: '${pen['hint']}'),
    ],
    {
      for (final key in ['asked', 'answer', 'source']) key: answers.last[key],
      'thinking': false,
      'said': '',
      'items': pen['items'],
    },
  );
}

Future<void> _lastPage(MockAgent agent) async {
  agent.open(
    worldPage,
    [
      worldRoot(['title', 'arcs']),
      worldTitle('You finished Dracula.\nLook what you’d already seen.'),
      part('arcs', 'LastPage', {
        'arcs': lastArcs,
        'total': draculaTotal,
        'at': at('/at'),
      }),
    ],
    {'at': 0},
  );
  if (!await agent.wait(900)) return;
  agent.update(worldPage, [
    part('theory', 'ThenNow', {
      'title': 'Your theory',
      'then': 'Renfield will turn on his Master.',
      'now': 'He did, in Chapter 21. You were 40% sure.',
      'when': 'Chapter 6',
      'verdict': 'right',
    }),
    part('mind', 'ThenNow', {
      'title': 'You changed your mind',
      'then': 'Mina worries too much.',
      'now': 'She’s the one who solved it.',
      'when': 'Chapter 5',
      'verdict': 'changed',
    }),
    part('again', 'Heading', {'text': 'Read it again, knowing'}),
    part('path', 'Suggestions', {
      'items': [
        'Chapter 2: what does he never do?',
        'Chapter 5: watch Mina’s hands',
        'Chapter 8: read it as Lucy',
      ],
      'chosen': at('/said'),
      'onAsk': event('reread', {'text': at('/said')}),
    }),
    worldRoot(['title', 'arcs', 'theory', 'mind', 'again', 'path']),
  ]);
}

const mysteryScenes = [
  StudioScene('table', 'The case table', 'Spread out the evidence', _table),
  StudioScene('knows', 'Who knows what', 'Secrets, by candlelight', _knows),
  StudioScene('eyes', 'Same scene, other eyes', 'One night, three ways', _eyes),
  StudioScene(
    'character',
    'Talk to a character',
    'Mina writes back',
    _character,
  ),
  StudioScene(
    'lastpage',
    'The last page',
    'The whole book opens up',
    _lastPage,
  ),
];
