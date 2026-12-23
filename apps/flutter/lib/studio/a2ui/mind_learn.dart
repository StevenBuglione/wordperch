import 'agent.dart';
import 'dracula.dart';
import 'mind_language.dart';
import 'mind_notes.dart';
import 'mind_rooms.dart';
import 'scenes.dart';
import 'studio_scene.dart';

const _page = Scenes.page;
const originCover = 'paint:On the Origin of Species|Charles Darwin|green';

const learnGroup = SceneGroup('Learn and remember', [
  StudioScene(
    'argument',
    'Take the argument apart',
    'Pull out a reason and see what falls',
    _argument,
    tint: 'meadow',
  ),
  StudioScene(
    'teach',
    'Teach it back',
    'Explain it to someone curious',
    _teach,
    tint: 'meadow',
  ),
  StudioScene(
    'five',
    'Five-minute return',
    'Lines you loved, just before you forget',
    _five,
  ),
  StudioScene(
    'sure',
    'What I think I know',
    'Say how sure you are, then find out',
    _sure,
  ),
  StudioScene(
    'tryit',
    'Try it in real life',
    'Turn advice into a one-week experiment',
    _tryIt,
    tint: 'sea',
  ),
  StudioScene(
    'language',
    'Read in another language',
    'Slide a story into a language you’re learning',
    playLanguage,
    tint: 'sea',
  ),
  StudioScene(
    'rebuild',
    'Rebuild it from memory',
    'Draw it first, then see the book’s version',
    _rebuild,
  ),
  StudioScene(
    'rooms',
    'Memory rooms',
    'Walk through a house full of ideas',
    playRooms,
    tint: 'meadow',
  ),
  StudioScene('smaller', 'Say it smaller', 'A chapter in six words', _smaller),
]);

Future<void> _argument(MockAgent agent) async {
  hear(agent, (said) async {
    final low = said.toLowerCase();
    agent.put(
      _page,
      '/pulled',
      low.contains('weak')
          ? 3
          : low.contains('hidden') || low.contains('granted')
          ? 4
          : -1,
    );
  });
  agent.open(
    _page,
    [
      fullPage(
        'What holds this up?',
        ['hall'],
        cover: originCover,
        dock: ['ask'],
      ),
      part('hall', 'ArgumentHall', {
        'claim':
            'Living things change, a little at a time, by natural selection',
        'reasons': at('/reasons'),
        'ground': at('/ground'),
        'pulled': at('/pulled'),
        'onPull': event('pull', {'pulled': at('/pulled')}),
      }),
      askBar([
        'Which reason is weakest?',
        'What’s hidden underneath?',
        'Rebuild it',
      ]),
    ],
    {
      'pulled': -1,
      'said': '',
      'reasons': [
        {
          'text': 'No two are alike',
          'weight': .92,
          'without':
              'If every animal were the same, there’d be nothing to choose between. The idea falls.',
        },
        {
          'text': 'Too many are born',
          'weight': .84,
          'without':
              'With room for everyone, no one is pushed out. Nothing decides who lives, and it falls.',
        },
        {
          'text': 'Children take after parents',
          'weight': 1,
          'without':
              'An advantage would vanish with its owner. Darwin didn’t know how this worked. It was his biggest worry.',
        },
        {
          'text': 'Breeders do it too',
          'weight': .1,
          'without':
              'It wobbles, and stands. Pigeon breeders make the idea easy to picture, but they don’t prove it.',
        },
      ],
      'ground': [
        {
          'text': 'The Earth is very, very old',
          'weight': .9,
          'without':
              'Small steps need an enormous amount of time. Take that away and everything sinks at once.',
        },
      ],
    },
  );
}

Map<String, Object?> _idea(
  String id,
  String name,
  double x,
  double y,
  List<String> to, {
  int held = 0,
  String page = '',
}) => {
  'id': id,
  'name': name,
  'x': x,
  'y': y,
  'to': to,
  'held': held,
  'page': page,
  'gap': page.isNotEmpty,
};

List<Message> _ideas(Set<String> held, [Set<String> gaps = const {}]) => [
  for (final (id, name, x, y, to, page) in const [
    ('vary', 'Everyone’s different', .24, .16, ['live'], 'Chapter 1'),
    ('many', 'Too many are born', .74, .2, ['live'], 'Chapter 3'),
    ('live', 'Some do better', .47, .45, ['pass'], 'Chapter 4'),
    ('pass', 'It’s passed on', .24, .73, ['change'], 'Chapter 5'),
    ('time', 'It takes ages', .77, .66, ['change'], 'Chapter 10'),
    ('change', 'New species', .56, .92, <String>[], 'Chapter 4'),
  ])
    _idea(
      id,
      name,
      x,
      y,
      to,
      held: held.contains(id) ? 1 : 0,
      page: gaps.contains(id) ? page : '',
    ),
];

Future<void> _teach(MockAgent agent) async {
  final held = <String>{};
  var step = 0;
  void show(
    String said,
    String asked,
    String mood,
    List<String> next, [
    Set<String> gaps = const {},
  ]) {
    agent
      ..put(_page, '/told', said)
      ..put(_page, '/ideas', _ideas(held, gaps))
      ..put(_page, '/mood', mood)
      ..put(_page, '/asked', asked)
      ..update(_page, [askBar(next, 'Explain it your way')]);
  }

  hear(agent, (said) async {
    step++;
    agent.put(_page, '/mood', '');
    if (!await agent.wait(500)) return;
    switch (step) {
      case 1:
        held.addAll(['vary', 'many']);
        show(
          said,
          'So some are faster, or paler. But why would that matter?',
          'got',
          ['The ones that fit survive', 'I’m not sure'],
        );
      case 2:
        held.add('live');
        show(
          said,
          'Oh! But then they die too. Doesn’t the luck die with them?',
          'puzzled',
          ['Their young take after them', 'Good question'],
        );
      case 3:
        held.add('pass');
        show(
          said,
          'And a whole new kind of animal? From that? How?',
          'puzzled',
          ['It just adds up', 'Show me where I’m stuck'],
          {'time', 'change'},
        );
      case 4:
        show(
          said,
          'I got lost there. You left out how long it takes. That’s Chapter 10.',
          'puzzled',
          ['Over millions of generations', 'Take me to Chapter 10'],
          {'time', 'change'},
        );
      default:
        held.addAll(['time', 'change']);
        show(
          said,
          'Tiny steps, for longer than I can imagine. Now I could tell someone else.',
          'got',
          ['Start again'],
        );
        if (step > 5 || said == 'Start again') {
          step = 0;
          held.clear();
          show(
            '',
            'I’ve never heard of natural selection. What is it?',
            '',
            _firstWords,
          );
        }
    }
  });
  agent.open(
    _page,
    [
      fullPage('Teach me', ['talk'], cover: originCover, dock: ['ask']),
      part('talk', 'TeachBack', {
        'ideas': at('/ideas'),
        'said': at('/told'),
        'asked': at('/asked'),
        'mood': at('/mood'),
        'opened': at('/opened'),
        'onOpen': event('page', {'idea': at('/opened')}),
      }),
      askBar(_firstWords, 'Explain it your way'),
    ],
    {
      'ideas': _ideas(held),
      'told': '',
      'asked': 'I’ve never heard of natural selection. What is it?',
      'mood': '',
      'opened': -1,
      'said': '',
    },
  );
}

const _firstWords = ['Too many are born, all a bit different'];

Future<void> _five(MockAgent agent) async => agent.open(
  _page,
  [
    part('root', 'DailyMix', {
      'moments': at('/moments'),
      'onDone': event('open', {'scene': 'all'}),
    }),
  ],
  {
    'moments': [
      {
        'cover': 'assets/welcome/moby-dick.jpg',
        'text': 'Call me Ishmael.',
        'hide': ['Ishmael'],
        'source': 'Moby-Dick. You marked this in March',
      },
      {
        'cover': 'assets/welcome/the-great-gatsby.jpg',
        'text':
            'So we beat on, boats against the current, borne back ceaselessly into the past.',
        'hide': ['current', 'past'],
        'source': 'The Great Gatsby, last line',
        'ask': 'Show me the words',
      },
      {
        'cover': 'assets/welcome/the-picture-of-dorian-gray.jpg',
        'text': 'The only way to get rid of a temptation is to yield to it.',
        'hide': ['temptation', 'yield'],
        'source': 'Lord Henry, in Dorian Gray',
        'ask': 'Show me the words',
      },
      {
        'cover': 'assets/welcome/the-great-gatsby.jpg',
        'second': 'assets/welcome/dracula.jpg',
        'text': 'One man can’t leave the past. One man can’t be left by it.',
        'hide': ['leave', 'left'],
        'source': 'A link between Gatsby and Jonathan. This one’s a guess',
        'ask': 'What connects them?',
      },
    ],
  },
);

Future<void> _sure(MockAgent agent) async => agent.open(
  _page,
  [
    fullPage('How sure are you?', ['dial']),
    part('dial', 'SureDial', {
      'claims': at('/claims'),
      'verdict': 'Try guessing lower when you haven’t reread the chapter.',
    }),
  ],
  {
    'claims': [
      {
        'text': 'Dr. Seward writes his diary by hand.',
        'real': false,
        'why': 'He speaks it into a phonograph.',
      },
      {
        'text': 'The Demeter comes ashore at Whitby.',
        'real': true,
        'why': 'In a storm, in Chapter 7.',
      },
      {
        'text': 'Jonathan and Mina marry in London.',
        'real': false,
        'why': 'They marry in Budapest, at his bedside.',
      },
      {
        'text': 'Lucy turns down Quincey Morris.',
        'real': true,
        'why': 'And Dr. Seward, on the same day.',
      },
      {
        'text': 'Van Helsing comes from Amsterdam.',
        'real': true,
        'why': 'Dr. Seward sends there for his old teacher.',
      },
    ],
  },
);

Future<void> _tryIt(MockAgent agent) async => agent.open(
  _page,
  [
    fullPage('This week', [
      'week',
    ], cover: 'paint:Autobiography|Benjamin Franklin|sea'),
    part('week', 'WeekTrial', {
      'advice':
          '“Speak not but what may benefit others or yourself; avoid trifling conversation.”',
      'source': 'Benjamin Franklin tried one virtue a week',
      'days': at('/days'),
      'last': at('/last'),
      'found':
          'You listened most at the weekend and least on Wednesday, when you were rushing. Worth a note?',
      'onFill': event('checkin', {'day': at('/last')}),
    }),
  ],
  {
    'last': null,
    'days': [
      {
        'day': 'Mon',
        'level': .45,
        'note': 'Monday. Caught yourself twice in one meeting.',
      },
      {
        'day': 'Tue',
        'level': .6,
        'note': 'Tuesday. Dinner was quieter, in a good way.',
      },
      {
        'day': 'Wed',
        'level': .25,
        'note': 'Wednesday. A rushed day. You forgot until bedtime.',
      },
      {'day': 'Thu', 'level': 0, 'note': 'Thursday. Better than yesterday.'},
      {'day': 'Fri', 'level': 0, 'note': 'Friday. Noted.'},
      {'day': 'Sat', 'level': 0, 'note': 'Saturday. Noted.'},
      {'day': 'Sun', 'level': 0, 'note': 'Sunday. That’s the whole week.'},
    ],
  },
);

Future<void> _rebuild(MockAgent agent) async {
  const cast = ['jonathan', 'mina', 'lucy', 'dracula', 'seward', 'arthur'];
  agent.open(
    _page,
    [
      fullPage('Who’s tied to whom?', ['web'], note: 'Up to Chapter 13'),
      part('web', 'RebuildWeb', {
        'people': at('/people'),
        'bonds': at('/bonds'),
        'shown': at('/shown'),
        'onReveal': event('reveal', {'shown': at('/shown')}),
      }),
    ],
    {
      'shown': false,
      'people': [
        for (final id in cast) draculaPeople.firstWhere((p) => p['id'] == id),
      ],
      'bonds': [
        for (final b in draculaBonds)
          if (cast.contains(b['from']) && cast.contains(b['to']))
            {
              ...b,
              if (b['from'] == 'jonathan' && b['to'] == 'mina')
                'label': 'Married',
            },
      ],
    },
  );
}

const _paragraph =
    'A1 storm1 drives1 the1 Demeter1 into1 Whitby1 harbour.0 No0 one0 is0 steering.0 The1 captain2 is1 dead,2 tied0 to0 the0 wheel0 with0 a0 crucifix0 in0 his0 hands,0 and0 the1 crew2 has1 vanished2 one0 by0 one.0 As0 the0 ship0 strikes0 the0 sand,0 a1 huge1 dog2 leaps1 ashore.2';

Future<void> _smaller(MockAgent agent) async {
  final words = [
    for (final w in _paragraph.split(' '))
      {
        'text': w.substring(0, w.length - 1),
        'keep': int.parse(w[w.length - 1]),
      },
  ];
  int find(String text) => words.indexWhere((w) => w['text'] == text);
  Message fact(String text, List<String> keys) => {
    'text': text,
    'words': [for (final k in keys) find(k)],
  };
  agent.open(
    _page,
    [
      fullPage('Chapter 7, smaller', ['small']),
      part('small', 'SayItSmaller', {
        'words': at('/words'),
        'goals': at('/goals'),
        'lost': at('/lost'),
      }),
    ],
    {
      'words': words,
      'goals': [
        {'count': 20},
        {'count': 6},
      ],
      'lost': [
        fact('no one was steering', ['steering.']),
        fact('the crucifix', ['crucifix']),
        fact('they went one by one', ['by']),
        fact('the storm', ['storm']),
        fact('where it happened', ['Whitby']),
        fact('that the dog was huge', ['huge']),
      ],
    },
  );
}
