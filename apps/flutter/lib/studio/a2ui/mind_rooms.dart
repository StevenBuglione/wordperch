import 'agent.dart';
import 'mind_books.dart';
import 'mind_learn.dart' show originCover;
import 'mind_notes.dart';
import 'scenes.dart';

const _page = Scenes.page;

const _darwin = <String, Object?>{
  'title': 'Darwin’s house',
  'rooms': [
    {
      'room': 'Front hall',
      'tint': 'brown',
      'idea':
          'Breeders made every fancy pigeon from one wild bird, just by choosing.',
      'scene': {
        'place': 'hall',
        'hour': 'day',
        'things': [
          {'kind': 'bird', 'at': 24, 'size': 2.2, 'color': 'grey'},
          {'kind': 'bird', 'at': 52, 'size': 2.9, 'color': 'white'},
          {
            'kind': 'bird',
            'at': 80,
            'size': 2,
            'color': 'orange',
            'facing': 'left',
          },
        ],
      },
    },
    {
      'room': 'Kitchen',
      'tint': 'teal',
      'idea': 'Too many mouths, one loaf. More are born than can live.',
      'scene': {
        'place': 'kitchen',
        'hour': 'day',
        'people': [
          {'id': 'a', 'at': 14, 'child': true, 'color': 'red'},
          {'id': 'b', 'at': 32, 'child': true, 'color': 'gold'},
          {
            'id': 'c',
            'at': 70,
            'child': true,
            'color': 'blue',
            'facing': 'left',
          },
          {
            'id': 'd',
            'at': 88,
            'child': true,
            'color': 'green',
            'facing': 'left',
          },
        ],
        'things': [
          {'id': 'table', 'kind': 'table', 'at': 51, 'size': .8},
          {'kind': 'bread', 'on': 'table', 'at': 51, 'size': 1.4},
        ],
      },
    },
    {
      'room': 'Portrait room',
      'tint': 'purple',
      'idea': 'The same nose in every portrait. Traits get passed on.',
      'scene': {
        'place': 'room',
        'hour': 'dusk',
        'people': [
          {
            'id': 'mother',
            'at': 38,
            'wears': 'dress',
            'hair': 'bun',
            'color': 'plum',
          },
          {
            'id': 'child',
            'at': 62,
            'child': true,
            'color': 'plum',
            'facing': 'left',
          },
        ],
        'things': [
          {'kind': 'picture', 'at': 16, 'shows': 'mother', 'size': 1.3},
          {'kind': 'picture', 'at': 84, 'shows': 'child', 'size': 1.3},
        ],
      },
    },
    {
      'room': 'Garden room',
      'tint': 'green',
      'idea': 'A tangled bank of plants and insects, all shaping one another.',
      'scene': {
        'place': 'garden',
        'hour': 'day',
        'mood': 'joyful',
        'things': [
          {'kind': 'flowers', 'at': 20, 'size': 1.8},
          {'kind': 'flowers', 'at': 52, 'size': 2.2, 'color': 'gold'},
          {'kind': 'flowers', 'at': 82, 'size': 1.7, 'color': 'purple'},
          {'kind': 'butterfly', 'at': 38, 'up': 70, 'size': 1.6},
          {
            'kind': 'butterfly',
            'at': 70,
            'up': 88,
            'size': 1.3,
            'color': 'blue',
          },
        ],
      },
    },
    {
      'room': 'Attic',
      'tint': 'gold',
      'idea': 'Everything old is kept up here. It all took an enormous time.',
      'thing': 'clock',
    },
  ],
};

const _voyage = <String, Object?>{
  'title': 'A trip to the Moon',
  'rooms': [
    {
      'room': 'The club',
      'tint': 'red',
      'idea':
          'Bored gun makers want something new to aim at. They pick the Moon.',
      'thing': 'globe',
    },
    {
      'room': 'The office',
      'tint': 'gold',
      'idea': 'The whole world chips in to pay for it.',
      'thing': 'coin',
    },
    {
      'room': 'The capsule',
      'tint': 'blue',
      'idea': 'Three men go, with two dogs for company.',
      'scene': {
        'place': 'cabin',
        'hour': 'night',
        'people': [
          {
            'id': 'a',
            'at': 26,
            'wears': 'suit',
            'hair': 'hat',
            'color': 'navy',
          },
          {
            'id': 'b',
            'at': 50,
            'wears': 'coat',
            'hair': 'beard',
            'color': 'olive',
          },
          {
            'id': 'c',
            'at': 74,
            'wears': 'suit',
            'color': 'red',
            'facing': 'left',
          },
        ],
        'things': [
          {'kind': 'dog', 'at': 12},
          {'kind': 'dog', 'at': 88, 'facing': 'left'},
        ],
      },
    },
  ],
};

Future<void> playRooms(MockAgent agent) async {
  final book = otherBook ? _voyage : _darwin;
  final count = (book['rooms']! as List).length;
  hear(agent, (said) async {
    final low = said.toLowerCase();
    final hide = low.contains('test');
    if (low.contains('walk')) {
      for (var i = 0; i < count; i++) {
        agent.put(_page, '/at', i);
        if (!await agent.wait(3600)) return;
      }
      agent.put(_page, '/at', -1);
      return;
    }
    agent
      ..put(_page, '/hidden', hide)
      ..put(_page, '/at', -1)
      ..update(_page, [
        askBar(
          hide
              ? ['Lift all the sheets', 'Walk me through']
              : ['Test me', 'Walk me through'],
          'Move an idea, or add one',
        ),
      ]);
  });
  agent.open(
    _page,
    [
      fullPage(
        '${book['title']}',
        ['house'],
        cover: otherBook
            ? 'paint:From the Earth to the Moon|Jules Verne|plum'
            : originCover,
        dock: ['ask'],
      ),
      part('house', 'MemoryHouse', {
        'rooms': at('/rooms'),
        'at': at('/at'),
        'hidden': at('/hidden'),
      }),
      askBar(['Test me', 'Walk me through'], 'Move an idea, or add one'),
    ],
    {'at': -1, 'hidden': false, 'said': '', 'rooms': book['rooms']},
  );
}
