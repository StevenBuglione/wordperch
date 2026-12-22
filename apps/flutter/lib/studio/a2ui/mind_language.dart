import 'agent.dart';
import 'mind_books.dart';
import 'mind_notes.dart';
import 'scenes.dart';

const _page = Scenes.page;

const _whitby = <String, Object?>{
  'title': 'A night in Whitby',
  'to': 'Español',
  'done': 'You’re reading Spanish',
  'scene': {
    'place': 'shore',
    'hour': 'night',
    'weather': 'fog',
    'mood': 'eerie',
    'things': [
      {'id': 'ship', 'kind': 'ship', 'at': 40, 'depth': 'far', 'size': 1.1},
      {'id': 'dog', 'kind': 'dog', 'at': 62, 'to': 84, 'enters': 1, 'moves': 2},
    ],
    'beats': [
      {'text': 'The ship arrives.'},
      {'text': 'A dog jumps down.'},
      {'text': 'It runs toward the cliff.'},
    ],
  },
  'lines': [
    {
      'words': [
        {'from': 'The', 'to': 'El', 'rank': 5},
        {'from': 'ship', 'to': 'barco', 'rank': 0, 'seen': true},
        {'from': 'arrives', 'to': 'llega', 'rank': 8},
        {'from': 'at night.', 'to': 'de noche.', 'rank': 1, 'seen': true},
      ],
    },
    {
      'words': [
        {'from': 'The', 'to': 'El', 'rank': 6},
        {'from': 'sea', 'to': 'mar', 'rank': 2, 'seen': true},
        {'from': 'is', 'to': 'está', 'rank': 9},
        {'from': 'dark.', 'to': 'oscuro.', 'rank': 3, 'seen': true},
      ],
    },
    {
      'words': [
        {'from': 'Nobody', 'to': 'Nadie', 'rank': 10},
        {'from': 'answers.', 'to': 'responde.', 'rank': 11},
      ],
    },
    {
      'words': [
        {'from': 'A', 'to': 'Un', 'rank': 7},
        {'from': 'dog', 'to': 'perro', 'rank': 4, 'seen': true},
        {'from': 'runs', 'to': 'corre', 'rank': 12},
        {'from': 'toward', 'to': 'hacia', 'rank': 13},
        {'from': 'the cliff.', 'to': 'el acantilado.', 'rank': 14},
      ],
    },
  ],
};

const _winter = <String, Object?>{
  'title': 'A winter evening',
  'to': 'Français',
  'done': 'You’re reading French',
  'scene': {
    'place': 'room',
    'hour': 'night',
    'weather': 'snow',
    'mood': 'warm',
    'people': [
      {
        'id': 'girl',
        'at': 56,
        'to': 62,
        'moves': 1,
        'pose': 'walk',
        'wears': 'dress',
        'hair': 'long',
        'color': 'blue',
      },
    ],
    'things': [
      {'kind': 'fireplace', 'at': 24},
      {'id': 'cat', 'kind': 'cat', 'at': 42},
      {'id': 'door', 'kind': 'door', 'at': 82},
    ],
    'beats': [
      {'text': 'The cat is by the fire.'},
      {'text': 'Someone knocks.', 'focus': 'door'},
    ],
  },
  'lines': [
    {
      'words': [
        {'from': 'It', 'to': 'Il', 'rank': 6},
        {'from': 'snows', 'to': 'neige', 'rank': 0, 'seen': true},
        {'from': 'outside.', 'to': 'dehors.', 'rank': 3, 'seen': true},
      ],
    },
    {
      'words': [
        {'from': 'The', 'to': 'Le', 'rank': 5},
        {'from': 'cat', 'to': 'chat', 'rank': 1, 'seen': true},
        {'from': 'sleeps', 'to': 'dort', 'rank': 7},
        {'from': 'near the', 'to': 'près du', 'rank': 10},
        {'from': 'fire.', 'to': 'feu.', 'rank': 2, 'seen': true},
      ],
    },
    {
      'words': [
        {'from': 'Someone', 'to': 'Quelqu’un', 'rank': 8},
        {'from': 'knocks', 'to': 'frappe', 'rank': 9},
        {'from': 'at the', 'to': 'à la', 'rank': 11},
        {'from': 'door.', 'to': 'porte.', 'rank': 4, 'seen': true},
      ],
    },
  ],
};

Future<void> playLanguage(MockAgent agent) async {
  final book = otherBook ? _winter : _whitby;
  agent.open(
    _page,
    [
      fullPage(
        '${book['title']}',
        ['words'],
        note: 'Gold words are ones you’ve looked up. Tap any word to flip it.',
      ),
      part('words', 'TwoTongues', {
        'lines': at('/lines'),
        'scene': at('/scene'),
        'level': at('/level'),
        'from': 'English',
        'to': at('/to'),
        'done': at('/done'),
      }),
    ],
    {...book, 'level': 0},
  );
  for (final level in [.07, .14, .2, .27, .34]) {
    if (!await agent.wait(700)) return;
    agent.put(_page, '/level', level);
  }
}
