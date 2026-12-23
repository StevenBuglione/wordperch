import 'agent.dart';
import 'story_data.dart';
import 'studio_scene.dart';
import 'world_kit.dart';
import 'world_moment_data.dart';
import 'world_span_data.dart';
import 'world_wide_data.dart';

Future<void> _scale(MockAgent agent) async => agent.open(worldPage, [
  part('root', 'DeepTime', oneOf(earthSpan, loafSpan)),
]);

Future<void> _decide(MockAgent agent) async => agent.open(
  worldPage,
  [
    part('root', 'StoodThere', {
      ...oneOf(petrov, moonLanding),
      'chosen': at('/chosen'),
    }),
  ],
  {'chosen': ''},
);

Future<void> _held(MockAgent agent) async {
  listen(
    agent,
    (said) => agent.put(
      worldPage,
      '/at',
      said.contains('wrong')
          ? 4
          : said.contains('argu')
          ? 5
          : said.contains('best')
          ? 0
          : 3,
    ),
  );
  agent.open(
    worldPage,
    [
      worldRoot(
        ['title', 'tree'],
        dock: ['ask'],
        cover: 'paint:On the Origin of Species|Charles Darwin|green',
      ),
      worldTitle('Has Darwin’s book held up?'),
      part('tree', 'HeldTree', {'claims': claims, 'at': at('/at')}),
      worldAsk(hint: 'Ask about a claim'),
    ],
    {
      'at': 0,
      'said': '',
      'items': [
        'What did he get wrong?',
        'What’s still argued?',
        'What was rewritten?',
        'His best idea',
      ],
    },
  );
}

Future<void> _poetry(MockAgent agent) async {
  listen(agent, (said) {
    agent.put(
      worldPage,
      '/show',
      said.contains('rhyme') || said.contains('eye')
          ? 'rhyme'
          : said.contains('break')
          ? 'break'
          : 'beat',
    );
    agent.put(
      worldPage,
      '/note',
      said.contains('rhyme') || said.contains('eye')
          ? 'Bright and night chime. Eye and symmetry only look like a pair, at least to our ears.'
          : said.contains('break')
          ? 'Three lines start with a hammer blow. The last one starts soft, and has an extra beat to climb.'
          : 'Strong, soft, strong, soft. It’s the beat of a hammer, or a heart.',
    );
  });
  agent.open(
    worldPage,
    [
      worldRoot(
        ['title', 'meter', 'note', 'prism'],
        dock: ['ask'],
        cover: 'paint:Songs of Experience|William Blake|rust',
      ),
      worldTitle('Poetry you can see'),
      part('meter', 'Meter', {
        'title': 'The Tyger',
        'poet': 'William Blake, 1794',
        'lines': tyger,
        'show': at('/show'),
      }),
      part('note', 'Prose', {'text': at('/note')}),
      part('prism', 'Prism', {
        'title': 'One Greek word, four translators',
        'word': 'polytropos',
        'meaning': 'The Odyssey’s first word for its hero',
        'versions': renderings,
        'at': at('/at'),
      }),
      worldAsk(hint: 'Ask how it works'),
    ],
    {
      'show': 'beat',
      'note':
          'Strong, soft, strong, soft. It’s the beat of a hammer, or a heart.',
      'at': 0,
      'said': '',
      'items': ['Where does it break?', 'Show the rhymes', 'Just the beat'],
    },
  );
}

Future<void> _council(MockAgent agent) async {
  var round = 'open';
  void speak(int n) {
    final (words, quoted, source) = councilTurns[round]![n.clamp(0, 2)];
    agent
      ..put(worldPage, '/words', words)
      ..put(worldPage, '/quoted', quoted)
      ..put(worldPage, '/source', source)
      ..put(worldPage, '/speaking', n);
  }

  void offer() => agent.put(worldPage, '/items', [
    if (round == 'open') 'But being alone hurts' else 'Start over',
    'Thoreau has me',
    'Donne has me',
    'The creature has me',
  ]);
  agent.open(
    worldPage,
    [
      worldRoot(
        ['hearth'],
        dock: ['ask'],
        cover: 'paint:Walden|Henry David Thoreau|rust',
      ),
      part('hearth', 'Hearth', {
        'question': 'Do we need other people?',
        'voices': councilVoices,
        for (final key in ['speaking', 'words', 'quoted', 'source', 'lean'])
          key: at('/$key'),
        'onTurn': event('turn', {'at': at('/speaking')}),
      }),
      worldAsk(hint: 'Push back, or ask them'),
    ],
    {
      'speaking': 0,
      'words': councilTurns['open']![0].$1,
      'quoted': true,
      'source': councilTurns['open']![0].$3,
      'lean': '',
      'said': '',
      'items': <String>[],
    },
  );
  offer();
  agent.onAction = (name, context) {
    if (name == 'turn') {
      speak((context['at'] as num?)?.toInt() ?? 0);
      return;
    }
    if (name != 'reshape') return;
    final said = '${context['text']}'.toLowerCase();
    final won = councilVoices.indexWhere(
      (v) => said.contains('${v['id']}') && said.contains('has me'),
    );
    if (won >= 0) {
      agent.put(worldPage, '/lean', councilVoices[won]['id']);
      return;
    }
    round = said.contains('start over') ? 'open' : 'push';
    if (round == 'open') agent.put(worldPage, '/lean', '');
    offer();
    speak(round == 'push' ? 2 : 0);
  };
}

Future<void> _together(MockAgent agent) async => agent.open(
  worldPage,
  [
    worldRoot(
      ['tv', 'note'],
      cover: oneOf(
        draculaCover,
        'paint:Around the World in Eighty Days|Jules Verne|gold',
      ),
    ),
    part('tv', 'RoomTv', {
      ...oneOf(countRoom, foggRoom),
      'mine': at('/mine'),
      'shown': at('/shown'),
    }),
    part('note', 'NoteLock', {
      ...oneOf(countNote, foggNote),
      'mine': at('/page'),
    }),
  ],
  {'mine': 0, 'shown': false, 'page': 188},
);

const wideScenes = [
  StudioScene(
    'scale',
    'To scale',
    'All of time in one scroll',
    _scale,
    tint: 'sea',
  ),
  StudioScene(
    'decide',
    'Stand where they stood',
    'Five missiles. Your call',
    _decide,
  ),
  StudioScene(
    'held',
    'Has this held up?',
    'Darwin’s claims, today',
    _held,
    tint: 'meadow',
  ),
  StudioScene(
    'poetry',
    'Poetry you can see',
    'Feel the beat and the rhyme',
    _poetry,
  ),
  StudioScene('council', 'Your council', 'Three books, one question', _council),
];

const togetherScenes = [
  StudioScene(
    'together',
    'Reading together',
    'Secret guesses, shared pages',
    _together,
    tint: 'sea',
  ),
];
