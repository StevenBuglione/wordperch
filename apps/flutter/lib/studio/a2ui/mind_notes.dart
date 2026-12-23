import 'agent.dart';
import 'scenes.dart';
import 'story_data.dart';
import 'studio_scene.dart';

const _page = Scenes.page;

Message fullPage(
  String title,
  List<String> children, {
  String? note,
  String? cover = draculaCover,
  List<String> dock = const [],
}) => part('root', 'FullPage', {
  'title': title,
  'note': ?note,
  'cover': ?cover,
  'children': children,
  'dock': dock,
});

Message askBar(List<String> items, [String hint = 'Change it, or ask why']) =>
    part('ask', 'AskBar', {
      'items': items,
      'hint': hint,
      'said': at('/said'),
      'onAsk': event('say', {'text': at('/said')}),
    });

void hear(MockAgent agent, Future<void> Function(String said) run) {
  agent.onAction = (name, context) async {
    if (name == 'say') await run('${context['text']}');
  };
}

final noteGroup = const SceneGroup('Your notes', [
  StudioScene(
    'answerback',
    'Notes that answer back',
    'Write a thought, then ask for a challenge',
    _answerBack,
  ),
  StudioScene(
    'desk',
    'Thinking desk',
    'Drag your notes until they make sense',
    _desk,
  ),
  StudioScene(
    'changed',
    'How I changed my mind',
    'Your own words, chapter by chapter',
    _changed,
  ),
  StudioScene(
    'livingnote',
    'Living notes',
    'A Notebook page that grows as you read',
    _livingNote,
  ),
  StudioScene(
    'sayit',
    'Say it, sort it',
    'Ramble for a minute, keep what matters',
    _sayIt,
  ),
  StudioScene(
    'writing',
    'From reading to writing',
    'An interview that turns into an outline',
    _writing,
  ),
]);

const _against = {
  'when': 'You, after Chapter 5',
  'text': 'Lucy tells Mina everything. There are no secrets between them.',
  'mark': 'no secrets between them',
};
const _support = {
  'when': 'You, after Chapter 8',
  'text':
      'Mina pins the shawl at Lucy’s throat and blames herself for the marks.',
  'mark': 'blames herself',
};

Future<void> _answerBack(MockAgent agent) async {
  const start = ['Challenge me', 'Find support', 'Leave it alone'];
  hear(agent, (said) async {
    final low = said.toLowerCase();
    if (low.contains('support')) {
      agent
        ..put(_page, '/reply', '')
        ..put(_page, '/other', _support)
        ..put(
          _page,
          '/question',
          'You saw her take the blame once before. Is that why she keeps quiet now?',
        );
    } else if (low.contains('alone')) {
      agent
        ..put(_page, '/question', '')
        ..put(_page, '/reply', 'Left just as you wrote it.');
      return;
    } else if (low.contains('changed') || low.contains('both')) {
      agent.put(
        _page,
        '/reply',
        'Linked. The two notes now point to each other, and neither has been edited.',
      );
      agent.update(_page, [askBar(start)]);
      return;
    } else {
      agent
        ..put(_page, '/reply', '')
        ..put(_page, '/other', _against)
        ..put(
          _page,
          '/question',
          'Three weeks ago you said they had no secrets. What changed?',
        );
    }
    await agent.wait(1600);
    if (agent.gone) return;
    agent.update(_page, [
      askBar(['I changed my mind', 'Both can be true', 'Find support']),
    ]);
  });
  agent.open(
    _page,
    [
      fullPage('Your note', ['talk'], dock: ['ask']),
      part('talk', 'NoteTalk', {
        'note': at('/note'),
        'other': at('/other'),
        'question': at('/question'),
        'reply': at('/reply'),
      }),
      askBar(start),
    ],
    {
      'note': {
        'when': 'Today, Chapter 13',
        'text':
            'Mina never told Lucy how worried she was. I think she was protecting her.',
        'mark': 'never told Lucy',
      },
      'other': _against,
      'question': '',
      'reply': '',
      'said': '',
    },
  );
}

const _deskCards = [
  {'kind': 'passage', 'group': 0, 'text': 'The mirror shows an empty room'},
  {'kind': 'passage', 'group': 1, 'text': 'Lucy walks in her sleep'},
  {'kind': 'note', 'group': 2, 'text': 'Why does nobody tell Mrs. Westenra?'},
  {'kind': 'note', 'group': 0, 'text': 'He never eats with Jonathan'},
  {
    'kind': 'passage',
    'group': 2,
    'text': 'Jonathan asks Mina not to read his journal',
  },
  {'kind': 'note', 'group': 1, 'text': 'She’s worse every morning'},
  {'kind': 'passage', 'group': 1, 'text': 'Two small marks on her throat'},
  {'kind': 'note', 'group': 0, 'text': 'The dog that jumped ashore?'},
  {'kind': 'note', 'group': 2, 'text': 'Van Helsing knows more than he says'},
];

Future<void> _desk(MockAgent agent) async {
  hear(agent, (said) async {
    final low = said.toLowerCase();
    final mode = low.contains('missing')
        ? 'missing'
        : low.contains('outline')
        ? 'outline'
        : low.contains('mess') || low.contains('back')
        ? 'loose'
        : 'sorted';
    agent.put(_page, '/mode', mode);
    agent.update(_page, [
      fullPage(
        switch (mode) {
          'outline' => 'Your outline',
          'missing' => 'One thing is missing',
          _ => 'Your desk',
        },
        ['desk'],
        note: switch (mode) {
          'outline' =>
            'Every line is still your card. The purple one is yours to answer.',
          'missing' =>
            'Your cards on secrets never say what the silence costs.',
          _ => 'Drag cards together. Two that belong will name themselves.',
        },
        dock: ['ask'],
      ),
      askBar(switch (mode) {
        'outline' => ['Back to the desk', 'What’s missing?'],
        'missing' => ['Make an outline', 'Group them for me'],
        _ => ['What’s missing?', 'Make an outline', 'Group them for me'],
      }),
    ]);
  });
  agent.open(
    _page,
    [
      fullPage(
        'Your desk',
        ['desk'],
        note: 'Drag cards together. Two that belong will name themselves.',
        dock: ['ask'],
      ),
      part('desk', 'ThinkingDesk', {
        'cards': at('/cards'),
        'groups': at('/groups'),
        'mode': at('/mode'),
        'missing': at('/missing'),
        'onMove': event('move'),
      }),
      askBar(['Group them for me', 'What’s missing?', 'Make an outline']),
    ],
    {
      'cards': _deskCards,
      'groups': [
        {'name': 'Not quite human', 'color': 0xffff7a59},
        {'name': 'Lucy is fading', 'color': 0xff7ab8ff},
        {'name': 'Who isn’t talking', 'color': 0xffffcf7a},
      ],
      'missing': {'group': 2, 'text': 'Who gets hurt because no one spoke up?'},
      'mode': 'loose',
      'said': '',
    },
  );
}

Future<void> _changed(MockAgent agent) async {
  agent.open(
    _page,
    [
      fullPage('The Count, and you', [
        'path',
      ], note: 'Drag down the line. These are your notes as you wrote them.'),
      part('path', 'OpinionPath', {
        'notes': at('/notes'),
        'at': at('/at'),
        'warm': 'I like him',
        'cold': 'He scares me',
      }),
    ],
    {
      'at': 0,
      'notes': [
        {
          'chapter': 2,
          'feel': .06,
          'word': 'Charming',
          'text':
              'Lonely old man. He wants someone to talk to, and he’s a perfect host.',
        },
        {
          'chapter': 2,
          'feel': .42,
          'word': 'Odd',
          'text': 'No reflection. I read that page twice.',
        },
        {
          'chapter': 3,
          'feel': .74,
          'word': 'Not a man',
          'text': 'He crawled down the wall head first. I take back “lonely”.',
        },
        {
          'chapter': 6,
          'feel': .36,
          'word': 'Forgotten',
          'text': 'He’s gone quiet since we got to Whitby. I almost miss him.',
        },
        {
          'chapter': 7,
          'feel': .82,
          'word': 'Patient',
          'text':
              'He was on that ship the whole time, one sailor after another.',
        },
        {
          'chapter': 13,
          'feel': .98,
          'word': 'Terrifying',
          'text':
              'Younger, in daylight, in the middle of London. Nobody looks twice.',
        },
      ],
    },
  );
  for (var i = 1; i < 6; i++) {
    if (!await agent.wait(900)) return;
    agent.put(_page, '/at', i);
  }
}

Future<void> _livingNote(MockAgent agent) async {
  agent.open(
    _page,
    [
      part('root', 'Page', {
        'cover': draculaCover,
        'children': ['title', 'one', 'people', 'two', 'map', 'three'],
        'dock': ['scrubber'],
      }),
      part('title', 'Heading', {'text': 'Who is really in danger?'}),
      part('one', 'LiveProse', {
        'text':
            'I started this page to keep the names straight. By Chapter {chapter} I’ve met {people}, and {danger}.',
        'facts': at('/facts'),
        'chapter': at('/chapter'),
      }),
      Scenes.peoplePart('Everyone I’ve met'),
      part('two', 'LiveProse', {
        'text': 'What bothers me is that {worry}.',
        'facts': at('/facts'),
        'chapter': at('/chapter'),
      }),
      Scenes.scrubber(),
    ],
    {...Scenes.book(4), 'facts': _facts},
  );
  await agent.stream(_page, [
    Scenes.mapPart(),
    part('three', 'Source', {'kind': 'notes', 'detail': 'updates as you read'}),
  ], gap: 700);
  for (var c = 5; c <= 13; c++) {
    if (!await agent.wait(420)) return;
    agent.put(_page, '/chapter', c);
  }
}

const _facts = [
  {
    'chapter': 1,
    'people': 'two people',
    'danger': 'one of them locks the doors',
    'worry': 'Jonathan is too polite to leave',
  },
  {
    'chapter': 5,
    'people': 'seven people',
    'danger': 'only Jonathan looks unsafe',
    'worry': 'everyone in England is so happy',
  },
  {
    'chapter': 8,
    'people': 'eight people',
    'danger': 'now it’s Lucy',
    'worry': 'she can’t remember her own nights',
  },
  {
    'chapter': 9,
    'people': 'nine people',
    'danger': 'Lucy is fading',
    'worry': 'only Van Helsing seems to have a guess',
  },
];

Future<void> _sayIt(MockAgent agent) async {
  agent.open(
    _page,
    [
      fullPage('After Chapter 13', [
        'say',
      ], note: 'A pretend recording. The microphone stays off.'),
      part('say', 'SayItSort', {
        'pieces': at('/pieces'),
        'kept': at('/kept'),
        'onKeep': event('keep', {'kept': at('/kept')}),
      }),
    ],
    {
      'kept': 0,
      'pieces': [
        {
          'kind': 'thought',
          'said': 'So Jonathan sees him in the street and it all comes back…',
          'text': 'Seeing the Count undoes months of healing',
        },
        {
          'kind': 'question',
          'said': '…wait, how is he out in daylight?',
          'text': 'How can the Count walk around in daylight?',
        },
        {
          'kind': 'passage',
          'said': 'there’s that bit where he looks young…',
          'text': 'Jonathan says the Count has grown young. Chapter 13',
        },
        {
          'kind': 'thought',
          'said': '…and Mina doesn’t push him. She just gets him home.',
          'text': 'Mina doesn’t push for answers. She gets him home first',
        },
        {
          'kind': 'question',
          'said': 'Is she going to open that journal now?',
          'text': 'Will Mina finally read the sealed journal?',
        },
      ],
    },
  );
}

const _interview = [
  (
    'What surprised you most?',
    ['How long everyone keeps quiet', 'That the Count seems so polite'],
    'Everyone in Whitby knows something, and nobody says it aloud.',
    'Chapter 10',
  ),
  (
    'Where do you see it first?',
    ['Jonathan sealing his journal', 'Mina hiding the shawl pin'],
    'Jonathan hands over his journal and asks never to discuss it.',
    'Chapter 9',
  ),
  (
    'Who pays for the silence?',
    ['Lucy, more than anyone', 'All of them, in the end'],
    'Lucy pays first. No one tells her what they fear.',
    'Chapter 12',
  ),
  (
    'So what are you really saying?',
    [
      'Keeping someone safe isn’t the same as keeping them in the dark',
      'Good manners can be dangerous',
    ],
    'Protecting someone isn’t the same as keeping them in the dark.',
    'Your own idea',
  ),
];

Future<void> _writing(MockAgent agent) async {
  var step = 0;
  final claims = <Message>[];
  agent.onAction = (name, context) async {
    if (name != 'answer' || step >= _interview.length) return;
    final (_, answers, claim, page) = _interview[step];
    final second = context['picked'] == 1;
    claims.add({
      'text': second && step == 3 ? '${answers[1]}.' : claim,
      'page': page,
    });
    step++;
    agent
      ..put(_page, '/claims', [...claims])
      ..put(_page, '/question', '')
      ..put(_page, '/title', switch (step) {
        1 => 'Something about silence',
        2 || 3 => 'What nobody said',
        _ => 'The polite silence of Dracula',
      });
    if (!await agent.wait(1200)) return;
    if (step < _interview.length) {
      agent
        ..put(_page, '/answers', _interview[step].$2)
        ..put(_page, '/question', _interview[step].$1);
    } else {
      agent
        ..put(_page, '/answers', <String>[])
        ..put(
          _page,
          '/question',
          'That’s your outline. The next sentence is yours to write.',
        );
    }
  };
  agent.open(
    _page,
    [
      fullPage('Find your essay', ['sheet']),
      part('sheet', 'EssaySheet', {
        'title': at('/title'),
        'claims': at('/claims'),
        'total': 4,
        'question': at('/question'),
        'answers': at('/answers'),
        'picked': at('/picked'),
        'onAnswer': event('answer', {'picked': at('/picked')}),
      }),
    ],
    {
      'title': 'No title yet',
      'claims': <Message>[],
      'question': _interview.first.$1,
      'answers': _interview.first.$2,
      'picked': -1,
    },
  );
}
