import 'dart:async';

import 'agent.dart';
import 'read_scenes.dart';
import 'scenes.dart';

class _Beat {
  const _Beat(this.stage, this.say, this.moves, [this.ms = 5600]);
  final String stage, say;
  final Map<String, Object?> moves;
  final int ms;
}

const _beats = [
  _Beat(
    'land',
    'This is where you are. Thirteen chapters in, and still in the dark.',
    {'/chapter': 0},
  ),
  _Beat(
    'land',
    'It all turns here, in Chapter 7, when a ship comes in with no crew.',
    {'/chapter': 7, '/thread': ''},
  ),
  _Beat(
    'map',
    'Watch the route. He leaves the castle by sea, and lands right where Lucy sleeps.',
    {'/chapter': 7},
    6400,
  ),
  _Beat(
    'people',
    'Now look at Lucy. Five people love her, and one line is red.',
    {'/chapter': 12, '/focus': 'lucy'},
    6200,
  ),
  _Beat(
    'people',
    'Mina is the one to watch. She’s the only friend Lucy and Jonathan share.',
    {'/focus': 'mina'},
    6000,
  ),
  _Beat('page', 'And the first clue was here all along, in a shaving mirror.', {
    '/lifted': true,
    '/line': 4,
  }, 6400),
];

Future<void> playGuide(MockAgent agent) async {
  var step = 0, run = 0;
  var speaking = true;
  final parts = [
    landPart(quiet: true),
    part('mapspace', 'Page', {
      'cover': 'assets/welcome/dracula.jpg',
      'children': ['map'],
    }),
    Scenes.mapPart(),
    part('peoplespace', 'Page', {
      'cover': 'assets/welcome/dracula.jpg',
      'children': ['people'],
    }),
    Scenes.peoplePart('Who’s in danger'),
    liftPart(quiet: true),
  ];
  const stages = {
    'land': 'land',
    'map': 'mapspace',
    'people': 'peoplespace',
    'page': 'page',
  };
  Message root(String stage) => part('root', 'Layers', {
    'children': [stages[stage]],
    'dock': ['guide'],
  });

  late Future<void> Function() talk;

  Future<void> show(int next, int ticket) async {
    step = next;
    final beat = _beats[step];
    agent.update(Scenes.page, [root(beat.stage)]);
    agent.put(Scenes.page, '/say', beat.say);
    agent.put(Scenes.page, '/done', (step + 1) / _beats.length);
    if (!await agent.wait(420) || ticket != run) return;
    for (final MapEntry(key: path, value: value) in beat.moves.entries) {
      agent.put(Scenes.page, path, value);
    }
    await agent.wait(beat.ms - 420);
  }

  talk = () async {
    final ticket = ++run;
    speaking = true;
    agent.put(Scenes.page, '/speaking', true);
    for (var i = step; i < _beats.length; i++) {
      if (ticket != run || agent.gone) return;
      await show(i, ticket);
    }
    if (ticket != run || agent.gone) return;
    speaking = false;
    step = 0;
    agent.put(Scenes.page, '/speaking', false);
  };

  void aside(String stage, String say, Map<String, Object?> moves) {
    run++;
    speaking = false;
    agent.update(Scenes.page, [root(stage)]);
    agent.put(Scenes.page, '/say', say);
    agent.put(Scenes.page, '/speaking', false);
    for (final MapEntry(key: path, value: value) in moves.entries) {
      agent.put(Scenes.page, path, value);
    }
  }

  agent.onAction = (name, context) {
    if (name == 'toggle') {
      if (speaking) {
        run++;
        speaking = false;
        agent.put(Scenes.page, '/speaking', false);
      } else {
        unawaited(talk());
      }
      return;
    }
    if (name != 'interrupt') return;
    switch (context['text']) {
      case 'Go back to her':
        step = 4;
        aside(
          'people',
          'Lucy, then. She said yes to Arthur, and the other two men stayed her friends. Press play when you’re ready.',
          {'/chapter': 12, '/focus': 'lucy'},
        );
      case 'Why does that matter?':
        aside(
          'land',
          'Because everyone holds one piece. Follow what’s written down and you’ll see the pieces start to meet.',
          {'/chapter': 0, '/thread': 'Things written down'},
        );
      default:
        step = 0;
        unawaited(talk());
    }
  };

  agent.open(
    Scenes.page,
    [
      root('land'),
      ...parts,
      part('guide', 'GuideBar', {
        'line': at('/say'),
        'speaking': at('/speaking'),
        'done': at('/done'),
        'asks': ['Go back to her', 'Why does that matter?', 'Start again'],
        'said': at('/said'),
        'onToggle': event('toggle'),
        'onAsk': event('interrupt', {'text': at('/said')}),
      }),
    ],
    {
      ...Scenes.book(1),
      ...pageState,
      'thread': '',
      'say': '',
      'speaking': true,
      'done': 0,
      'said': '',
    },
  );
  await talk();
}
