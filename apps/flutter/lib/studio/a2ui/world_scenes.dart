import 'agent.dart';
import 'story_data.dart';
import 'studio_scene.dart';
import 'world_kit.dart';
import 'world_loom_data.dart';
import 'world_mystery.dart';
import 'world_stage_data.dart';
import 'world_story_data.dart';
import 'world_wide.dart';

const _filters = {
  'Only Mina’s side': ['mina', 'jonathan', 'lucy'],
  'Follow the danger': ['count', 'renfield', 'jonathan'],
  'Around Lucy': ['lucy', 'mina', 'arthur', 'seward', 'quincey', 'helsing'],
  'Everyone': <String>[],
};
const _filtersTwo = {
  'Just the two of them': ['elizabeth', 'darcy'],
  'Follow Wickham': ['wickham', 'lydia', 'elizabeth'],
  'Jane and Bingley': ['jane', 'bingley'],
  'Everyone': <String>[],
};

Future<void> _threads(MockAgent agent) async {
  final filters = oneOf(_filters, _filtersTwo);
  listen(agent, (said) {
    for (final MapEntry(:key, :value) in filters.entries) {
      if (key.toLowerCase() == said) agent.put(worldPage, '/only', value);
    }
  });
  agent.open(
    worldPage,
    [
      worldRoot(
        ['title', 'loom'],
        dock: ['ask'],
        cover: oneOf(
          draculaCover,
          'paint:Pride and Prejudice|Jane Austen|green',
        ),
      ),
      worldTitle('How their lives weave together'),
      part('loom', 'Loom', {
        'people': oneOf(loomPeople, loomPeopleTwo),
        'moments': oneOf(loomMoments, loomMomentsTwo),
        'at': at('/at'),
        'only': at('/only'),
      }),
      worldAsk(),
    ],
    {'at': 3, 'only': <String>[], 'said': '', 'items': filters.keys.toList()},
  );
}

Future<void> _time(MockAgent agent) async {
  void offer(bool straight) => agent.put(worldPage, '/items', [
    straight ? 'Put it back' : 'Untangle it',
    'What came first?',
    'What did Jonathan miss?',
  ]);
  listen(agent, (said) {
    if (said.contains('untangle')) {
      agent.put(worldPage, '/straight', true);
      offer(true);
    } else if (said.contains('back')) {
      agent.put(worldPage, '/straight', false);
      offer(false);
    } else {
      agent.put(worldPage, '/at', said.contains('first') ? 7 : 3);
    }
  });
  agent.open(
    worldPage,
    [
      worldRoot(['title', 'time'], dock: ['ask']),
      worldTitle('Told one way, lived another'),
      part('time', 'Untangle', {
        'events': timeEvents,
        'at': at('/at'),
        'straight': at('/straight'),
      }),
      worldAsk(),
    ],
    {'at': 3, 'straight': false, 'said': '', 'items': <String>[]},
  );
  offer(false);
}

Future<void> _family(MockAgent agent) async {
  agent.open(
    worldPage,
    [
      worldRoot(
        ['title', 'grove', 'which'],
        dock: ['rail'],
        cover: 'paint:Wuthering Heights|Emily Brontë|green',
      ),
      worldTitle('Wuthering Heights, by family'),
      part('grove', 'Grove', {
        'people': familyPeople,
        'ties': familyTies,
        'steps': familySteps,
        'step': at('/step'),
        'focus': at('/focus'),
      }),
      worldRail(familySteps, '/step'),
      part('which', 'Suggestions', {
        'items': at('/items'),
        'chosen': at('/said'),
        'onAsk': event('reshape', {'text': at('/said')}),
      }),
    ],
    {
      'step': 0,
      'focus': <String>[],
      'said': '',
      'items': ['Which Catherine?', 'Why all the Lintons?'],
    },
  );
  listen(agent, (said) {
    if (said.contains('catherine')) {
      agent.put(worldPage, '/step', 3);
      agent.put(worldPage, '/focus', ['catherine', 'cathy']);
    } else {
      agent.put(worldPage, '/step', 3);
      agent.put(worldPage, '/focus', ['edgar', 'linton']);
    }
  });
  for (var i = 1; i < 4; i++) {
    if (!await agent.wait(1500)) return;
    agent.put(worldPage, '/step', i);
  }
}

Future<void> _stage(MockAgent agent) async => agent.open(
  worldPage,
  [
    worldRoot(
      ['stage', 'from'],
      dock: ['rail'],
      cover: oneOf(
        draculaCover,
        'paint:Treasure Island|Robert Louis Stevenson|sea',
      ),
    ),
    part('stage', 'FloorStage', {
      'rooms': oneOf(stageRooms, stageRoomsTwo),
      'doors': oneOf(stageDoors, stageDoorsTwo),
      'people': oneOf(stagePeople, stagePeopleTwo),
      'beats': oneOf(stageBeats, stageBeatsTwo),
      'beat': at('/beat'),
    }),
    part('from', 'Source', {
      'kind': 'book',
      'detail': oneOf(
        'Chapter 11, with a guessed floor plan',
        'Chapters 11 and 12, plan guessed',
      ),
    }),
    worldRail(oneOf(stageBeats, stageBeatsTwo), '/beat'),
  ],
  {'beat': 0},
);

final worldScenes = <SceneGroup>[
  const SceneGroup('Inside the story', [
    StudioScene(
      'threads',
      'Woven storylines',
      'See lives meet and part',
      _threads,
    ),
    StudioScene(
      'time',
      'Time untangler',
      'Told order against real order',
      _time,
    ),
    StudioScene(
      'family',
      'Living family tree',
      'Two Catherines, told apart',
      _family,
      tint: 'meadow',
    ),
    StudioScene('stage', 'The stage', 'Watch a scene from above', _stage),
    ...mysteryScenes,
  ]),
  const SceneGroup('The bigger picture', wideScenes),
  const SceneGroup('Together', togetherScenes),
];
