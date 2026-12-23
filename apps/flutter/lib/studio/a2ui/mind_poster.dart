import 'agent.dart';
import 'mind_books.dart';
import 'mind_notes.dart';
import 'scenes.dart';

const _gatsby = <String, Object?>{
  'quote':
      'So we beat on, boats against the current, borne back ceaselessly into the past.',
  'source': 'The Great Gatsby',
  'scene': {
    'place': 'shore',
    'hour': 'night',
    'color': 'teal',
    'people': [
      {
        'id': 'gatsby',
        'at': 34,
        'wears': 'suit',
        'color': 'white',
        'pose': 'reach',
      },
    ],
    'things': [
      {'kind': 'boat', 'at': 74, 'depth': 'far', 'size': 1.2},
      {'kind': 'lantern', 'at': 88, 'up': 34, 'depth': 'far', 'color': 'green'},
    ],
  },
  'styles': [
    {'layout': 'full', 'name': 'Across the water', 'color': 'navy'},
    {
      'layout': 'print',
      'name': 'Old print',
      'color': 'navy',
      'scene': {
        'place': 'sea',
        'hour': 'dusk',
        'things': [
          {'kind': 'boat', 'at': 50, 'size': 1.8},
        ],
      },
    },
    {'layout': 'arch', 'name': 'Evening window', 'color': 'teal'},
  ],
};

const _origin = <String, Object?>{
  'quote': 'There is grandeur in this view of life.',
  'source': 'On the Origin of Species',
  'scene': {
    'place': 'garden',
    'hour': 'dawn',
    'mood': 'joyful',
    'things': [
      {'kind': 'tree', 'at': 80},
      {'kind': 'flowers', 'at': 22, 'size': 1.9},
      {'kind': 'flowers', 'at': 46, 'size': 1.5, 'color': 'gold'},
      {'kind': 'bird', 'at': 60, 'size': 1.8, 'color': 'red'},
      {'kind': 'butterfly', 'at': 34, 'up': 76, 'size': 1.5},
    ],
  },
  'styles': [
    {'layout': 'arch', 'name': 'Garden window', 'color': 'green'},
    {
      'layout': 'print',
      'name': 'Field note',
      'color': 'olive',
      'scene': {
        'place': 'shore',
        'hour': 'day',
        'things': [
          {'kind': 'bird', 'at': 32, 'size': 2.6, 'color': 'brown'},
          {
            'kind': 'bird',
            'at': 70,
            'size': 2,
            'color': 'gold',
            'facing': 'left',
          },
        ],
      },
    },
    {'layout': 'full', 'name': 'First light', 'color': 'olive'},
  ],
};

Future<void> playPoster(MockAgent agent) async => agent.open(Scenes.page, [
  fullPage('Make a poster', ['wall']),
  part('wall', 'PosterWall', {
    'styles': at('/styles'),
    'scene': at('/scene'),
    'quote': at('/quote'),
    'source': at('/source'),
    'onSave': event('keep', {'poster': at('/source')}),
  }),
], otherBook ? _origin : _gatsby);
