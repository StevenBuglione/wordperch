import 'agent.dart';
import 'dracula.dart';
import 'kit/models.dart';
import 'kit/samples.dart';
import 'read_data.dart';
import 'read_scenes.dart';
import 'scenes.dart';
import 'story_data.dart';
import 'studio_scene.dart';
import 'touch_data.dart';

const _darwin = 'paint:On the Origin of Species|Charles Darwin|green';

const instrumentScenes = SceneGroup('Make it yours', [
  StudioScene(
    'instrument',
    'Make your own instrument',
    'Ask for it once and it keeps watching the book',
    _instrument,
  ),
  StudioScene(
    'asks',
    'Questions with controls',
    'Answer with a turn or a tap, never a form',
    _asks,
  ),
  StudioScene(
    'model',
    'A working model',
    'Predict it, run it, see why',
    _model,
    tint: 'forest',
  ),
  StudioScene(
    'theory',
    'Your theory board',
    'Pin the clues, then find out',
    _theory,
  ),
]);

final edgeScenes = SceneGroup('Coming and going', [
  StudioScene(
    'back',
    'Welcome back',
    'It knows how long you’ve been away',
    (agent) async => _full(
      agent,
      'WelcomeBack',
      {
        'gaps': at('/gaps'),
        'gap': at('/gap'),
        'next': at('/next'),
        'onGo': event('open', {'scene': at('/next')}),
      },
      {'gaps': awayGaps, 'gap': 1, 'next': ''},
    ),
  ),
  StudioScene(
    'closing',
    'Closing the book',
    'Keep one line, then lights out',
    (agent) async => _full(agent, 'NightClose', closingProps, {'kept': -1}),
  ),
  StudioScene(
    'atmosphere',
    'Atmosphere',
    'The light on the page follows the story',
    (agent) async => _full(
      agent,
      'MoodPages',
      {'passages': moodPassages, 'on': at('/on')},
      {'on': true},
    ),
  ),
]);

final farScenes = SceneGroup('Beyond the app', [
  StudioScene(
    'kit',
    'Scenes from words',
    'Nine books, one drawing kit',
    (agent) async => _full(agent, 'SceneBoard', {'scenes': sceneSamples}, {}),
  ),
  StudioScene(
    'tv',
    'On the TV',
    'Your phone flies the story on the big screen',
    (agent) async => _full(
      agent,
      'TvRoom',
      {
        'title': 'Dracula',
        'chapters': landChapters(),
        'lights': landLights,
        'threads': landThreads,
        'place': draculaPlace,
        'chapter': at('/chapter'),
      },
      {'chapter': 0},
    ),
  ),
  const StudioScene(
    'lock',
    'On your lock screen',
    'One question, one tap, and what’s playing',
    _lock,
  ),
  const StudioScene(
    'pencil',
    'Circle to ask',
    'Draw around words with a finger or a pencil',
    _pencil,
  ),
  StudioScene(
    'sketch',
    'Sketch to diagram',
    'Rough circles turn into a real map',
    (agent) async => _full(agent, 'SketchPad', {
      'names': ['Lucy', 'Mina', 'Arthur', 'Van Helsing', 'Seward'],
    }, const {}),
  ),
  StudioScene(
    'camera',
    'Point at a paper book',
    'A printed page gets the same help',
    (agent) async => _full(
      agent,
      'PaperLens',
      {
        'text': paperText,
        'book': 'Dracula',
        'place': 'Chapter 1',
        'marks': paperMarks,
        'found': at('/found'),
        'picked': at('/picked'),
        'onScan': event('scan'),
      },
      {'found': false, 'picked': -1},
    ),
  ),
  const StudioScene(
    'plugin',
    'A card from a plugin',
    'Tonight’s real moon, from someone else’s plugin',
    _plugin,
    tint: 'sea',
  ),
]);

const closingProps = <String, Object?>{
  'cover': draculaCover,
  'lines': keepLines,
  'kept': {'@path': '/kept'},
  'tomorrow':
      'Tomorrow, Mina is in London with a diary she still hasn’t opened.',
  'onKeep': {
    'event': {
      'name': 'keep',
      'context': {
        'line': {'@path': '/kept'},
      },
    },
  },
};

Message theoryPart() => part('theory', 'TheoryBoard', {
  'theory': 'The Count is already in England',
  'from': 'Your theory, in Chapter 9',
  'next': 'Read on to Chapter 13',
  'clues': theoryClues,
  'pinned': at('/pinned'),
  'sure': at('/sure'),
  'settled': at('/settled'),
  'verdict': theoryVerdict,
  'onSettle': event('settle', {'pinned': at('/pinned'), 'sure': at('/sure')}),
});

void _full(MockAgent agent, String card, Message props, Message data) =>
    agent.open(Scenes.page, [part('root', card, props)], data);

Message _page(
  List<String> children, {
  List<String> dock = const [],
  String cover = draculaCover,
}) =>
    part('root', 'Page', {'cover': cover, 'children': children, 'dock': dock});

Future<void> _instrument(MockAgent agent) async {
  var run = 0;
  Future<void> scan(int place) async {
    final ticket = ++run;
    agent.put(Scenes.page, '/picked', -1);
    agent.put(Scenes.page, '/scanned', 0);
    for (var c = 1; c <= place * 4; c++) {
      if (!await agent.wait(75) || ticket != run) return;
      agent.put(Scenes.page, '/scanned', c / 4);
    }
  }

  void shape(
    String name,
    String unit,
    List<Object?> hits,
    int total,
    int place,
  ) {
    for (final MapEntry(key: path, value: value) in {
      '/name': name,
      '/unit': unit,
      '/hits': hits,
      '/total': total,
      '/place': place,
    }.entries) {
      agent.put(Scenes.page, path, value);
    }
  }

  agent.onAction = (name, context) async {
    if (name != 'reshape') return;
    switch (context['text']) {
      case 'Only ones Jonathan catches':
        shape(
          'Lies Jonathan sees through',
          'lie',
          [
            for (final lie in lies)
              if (lie['caught'] == true) lie,
          ],
          draculaTotal,
          draculaPlace,
        );
        await scan(draculaPlace);
      case 'Use it on Dorian Gray':
        shape(
          'Every time the picture changes hands or face',
          'time',
          [...pictureHits],
          20,
          20,
        );
        await scan(20);
      default:
        shape(
          'Every lie the Count tells',
          'lie',
          [...lies],
          draculaTotal,
          draculaPlace,
        );
        await scan(draculaPlace);
    }
  };
  agent.open(
    Scenes.page,
    [
      _page(['tracker'], dock: ['bar']),
      part('tracker', 'Tracker', {
        for (final key in [
          'name',
          'unit',
          'hits',
          'total',
          'place',
          'scanned',
          'picked',
        ])
          key: at('/$key'),
      }),
      part('bar', 'AskBar', {
        'items': [
          'Only ones Jonathan catches',
          'Use it on Dorian Gray',
          'Start over',
        ],
        'hint': 'Track anything in this book',
        'said': at('/said'),
        'onAsk': event('reshape', {'text': at('/said')}),
      }),
    ],
    {
      'name': 'Every lie the Count tells',
      'unit': 'lie',
      'hits': lies,
      'total': draculaTotal,
      'place': draculaPlace,
      'scanned': 0,
      'picked': -1,
      'said': '',
    },
  );
  await scan(draculaPlace);
}

Future<void> _asks(MockAgent agent) async {
  agent.onAction = (name, context) async {
    if (name != 'plan') return;
    final minutes = (context['minutes']! as num).round();
    final scared = context['mood'] != 1;
    final chapters = minutes ~/ 22;
    agent.update(Scenes.page, [
      _page(['done', 'plan', 'go', 'again']),
      part('done', 'Heading', {'text': 'Your evening is ready'}),
      part('plan', 'Prose', {
        'text':
            '${chapters == 0
                ? 'You’ll get partway through Chapter 13'
                : chapters == 1
                ? 'You’ll finish Chapter 13'
                : 'You’ll finish Chapter ${13 + chapters - 1}'} in $minutes minutes. ${scared ? 'No notes will pop up. The lights go down as you read.' : 'I’ll stop you once, at a line worth a second look.'}',
      }),
      part('go', 'Button', {
        'label': 'Start reading',
        'onPress': event('open', {'scene': scared ? 'atmosphere' : 'lift'}),
      }),
      part('again', 'Button', {
        'label': 'Change it',
        'quiet': true,
        'onPress': event('open', {'scene': 'asks'}),
      }),
    ]);
  };
  agent.open(
    Scenes.page,
    [
      _page(['one']),
    ],
    {'minutes': 25, 'mood': -1},
  );
  await agent.stream(Scenes.page, [
    _page(['one', 'dial', 'two', 'pick', 'go']),
    part('one', 'Heading', {'text': 'How long have you got?'}),
    part('dial', 'NightDial', {'minutes': at('/minutes')}),
    part('two', 'Heading', {'text': 'What kind of night?'}),
    part('pick', 'ScenePick', {
      'options': [
        {
          'scene': {'place': 'castle', 'hour': 'night'},
          'text': 'Scare me and leave me to it',
        },
        {'scene': 'room', 'text': 'Slow down and look closer'},
      ],
      'picked': at('/mood'),
      'onPick': event('mood', {'choice': at('/mood')}),
    }),
    part('go', 'Button', {
      'label': 'Set up my evening',
      'onPress': event('plan', {
        'minutes': at('/minutes'),
        'mood': at('/mood'),
      }),
    }),
  ], gap: 160);
}

Future<void> _model(MockAgent agent) async => agent.open(
  Scenes.page,
  [
    _page(['title', 'line', 'lab', 'from'], cover: _darwin),
    part('title', 'Heading', {'text': 'How does a species change?'}),
    part('line', 'Prose', {
      'text':
          'Darwin says each slight variation, if useful, is preserved. These moths live on dark bark, and birds eat the ones they can see.',
    }),
    part('lab', 'ModelLab', {
      'model': mothModel,
      'dials': at('/dials'),
      'guess': at('/guess'),
      'onFinish': event('ran', {'dials': at('/dials'), 'guess': at('/guess')}),
    }),
    part('from', 'Source', {
      'kind': 'outside',
      'detail': 'Moths on bark were studied after Darwin’s time',
    }),
  ],
  {
    'dials': [.85, .55],
    'guess': .35,
  },
);

Future<void> _theory(MockAgent agent) async => agent.open(
  Scenes.page,
  [
    _page(['theory']),
    theoryPart(),
  ],
  {
    'pinned': ['house'],
    'sure': .4,
    'settled': false,
  },
);

Future<void> _lock(MockAgent agent) async {
  _full(
    agent,
    'LockScreen',
    {
      'scene': const {
        'place': 'sea',
        'hour': 'night',
        'weather': 'rain',
        'things': [
          {'kind': 'ship', 'at': 46, 'depth': 'far', 'size': 1.2},
        ],
      },
      'time': '9:41',
      'day': 'Tuesday, December 22',
      'cover': draculaCover,
      'title': 'Chapter 13',
      'left': at('/left'),
      'progress': at('/progress'),
      'playing': at('/playing'),
      'question': 'Who filled Lucy’s room with garlic flowers?',
      'choices': [
        {'text': 'Seward'},
        {'text': 'Van Helsing', 'right': true},
        {'text': 'Arthur'},
      ],
      'picked': at('/picked'),
      'reply':
          'Van Helsing, in Chapter 10. He wouldn’t say why. I’ll ask you again in nine days.',
      'onOpen': event('open', {'scene': 'lift'}),
    },
    {'left': '18 minutes left', 'progress': .4, 'playing': true, 'picked': -1},
  );
  for (var i = 0; i < 60; i++) {
    if (!await agent.wait(1000)) return;
    agent.put(Scenes.page, '/progress', .4 + i * .002);
  }
}

Future<void> _pencil(MockAgent agent) async {
  agent.onAction = (name, context) {
    if (name != 'circle') return;
    final words = '${context['words']}'.toLowerCase();
    agent.put(
      Scenes.page,
      '/said',
      words.contains('mirror') || words.contains('no reflection')
          ? 'He’s standing right there, and the glass shows an empty room. It’s the first thing Jonathan sees that can’t be explained.'
          : words.contains('morning')
          ? 'A perfectly polite greeting, from someone he never heard come in.'
          : words.contains('glass')
          ? 'He could see the whole room in it. So he should have seen anyone walking up behind him.'
          : words.contains('error')
          ? 'He has already doubted his eyes once. Now he’s ruling out a mistake, like a careful witness.'
          : words.contains('shoulder')
          ? 'So close he could touch him. That’s why the empty mirror is worse than if he’d been across the room.'
          : 'Short, plain words. He’s keeping himself calm by writing down only what he saw.',
    );
  };
  _full(
    agent,
    'InkPage',
    {
      'text': inkText,
      'said': at('/said'),
      'circled': at('/circled'),
      'onCircle': event('circle', {'words': at('/circled')}),
    },
    {'said': '', 'circled': ''},
  );
}

Future<void> _plugin(MockAgent agent) async => agent.open(
  Scenes.page,
  [
    _page(['title', 'sky', 'from'], cover: 'paint:Night|Sky|sea'),
    part('title', 'Heading', {'text': 'What moon is out tonight?'}),
    part('sky', 'NightSky', {
      'today': at('/today'),
      'ahead': at('/ahead'),
      'note': 'Slide along the moons to see the nights ahead.',
    }),
    part('from', 'Source', {
      'kind': 'outside',
      'detail': 'Worked out by the Night Sky plugin',
    }),
  ],
  {'today': DateTime.now().toIso8601String(), 'ahead': 0},
);
