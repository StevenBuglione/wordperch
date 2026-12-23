import 'agent.dart';
import 'mind_books.dart';
import 'mind_notes.dart';
import 'scenes.dart';

const _page = Scenes.page;

const _whitby = <String, Object?>{
  'title': 'One day in Whitby',
  'note': 'In the style of an old guidebook. The map’s a sketch.',
  'ground': 'land',
  'terrain': [
    {
      'kind': 'water',
      'name': 'North Sea',
      'label': [72, 10],
      'area': [
        [-10, -10],
        [110, -10],
        [110, 25],
        [82, 21],
        [55, 24],
        [30, 17],
        [-10, 22],
      ],
    },
    {
      'kind': 'water',
      'line': [
        [40, 15],
        [41, 38],
        [36, 60],
        [42, 82],
        [38, 108],
      ],
      'wide': 34,
    },
    {
      'kind': 'built',
      'area': [
        [2, 32],
        [29, 34],
        [27, 62],
        [30, 88],
        [2, 92],
      ],
    },
    {
      'kind': 'built',
      'area': [
        [50, 38],
        [62, 40],
        [60, 74],
        [51, 78],
      ],
    },
    {
      'kind': 'park',
      'area': [
        [68, 32],
        [104, 30],
        [106, 90],
        [72, 84],
        [66, 58],
      ],
    },
  ],
  'stops': [
    {
      'when': 'Early morning',
      'hour': 'dawn',
      'thing': 'boat',
      'name': 'The harbour',
      'text': 'Start by the boats, while the fish market’s still busy.',
      'wet': 'Start under cover, with something hot near the harbour.',
      'x': 22,
      'y': 74,
    },
    {
      'when': 'Late morning',
      'hour': 'day',
      'thing': 'bridge',
      'name': 'The 199 steps',
      'text':
          'Cross the bridge, then climb slowly. Turn round halfway for the red roofs.',
      'wet': 'The stone gets slippery. Take the railing side.',
      'x': 56,
      'y': 58,
    },
    {
      'when': 'Afternoon',
      'hour': 'day',
      'thing': 'cross',
      'name': 'St Mary’s Church',
      'text': 'Mina and Lucy sit in this churchyard. Find a bench.',
      'wet': 'Wait out the rain inside, among the old box pews.',
      'x': 66,
      'y': 34,
    },
    {
      'when': 'Evening',
      'hour': 'dusk',
      'thing': 'tower',
      'name': 'The Abbey',
      'text': 'Come for the last light through the empty windows.',
      'wet': 'Mist suits it. Stay on the paths and off the cliff edge.',
      'x': 86,
      'y': 48,
    },
  ],
};

const _fogg = <String, Object?>{
  'title': 'London to Suez in a week',
  'note': 'From Around the World in Eighty Days. The map’s a sketch.',
  'ground': 'land',
  'terrain': [
    {
      'kind': 'water',
      'area': [
        [43.4, -1.6],
        [46, -1.2],
        [47.5, -2.6],
        [48.4, -4.7],
        [48.7, -1.7],
        [49.7, -1.6],
        [49.4, 0.1],
        [50.9, 1.7],
        [51.9, 4],
        [53.4, 6.5],
        [55, 8.3],
        [60, 8],
        [60, -20],
        [43, -20],
        [43.5, -8],
      ],
    },
    {
      'kind': 'land',
      'area': [
        [50.1, -5.5],
        [50.5, -3.5],
        [50.8, 0],
        [51.3, 1.4],
        [52.8, 1.7],
        [53, 0.3],
        [55, -1.5],
        [58, -2],
        [58.5, -5],
        [56, -5.5],
        [54.8, -3.2],
        [53.3, -4.4],
        [51.7, -5],
        [51.4, -3],
      ],
    },
    {
      'kind': 'water',
      'name': 'Mediterranean',
      'label': [34.6, 18],
      'area': [
        [43.2, 6.2],
        [44.3, 8.8],
        [43.9, 10.2],
        [42.4, 11.2],
        [41.2, 12.9],
        [40.6, 14.5],
        [39.9, 15.8],
        [38.2, 15.8],
        [37.9, 16.1],
        [38.9, 16.9],
        [40.4, 16.9],
        [39.9, 18.3],
        [40.7, 18],
        [41.9, 16.1],
        [42.6, 14],
        [43.6, 13.5],
        [45.3, 12.4],
        [45.6, 13.6],
        [44, 15.2],
        [42.4, 18.5],
        [41, 19.4],
        [39.5, 20.1],
        [38, 21.3],
        [36.6, 22.5],
        [38, 23.8],
        [40.5, 23],
        [40.7, 26],
        [38.4, 26.5],
        [36.7, 28],
        [36.2, 32],
        [36.8, 35],
        [33.5, 35],
        [31.4, 34],
        [31.3, 31],
        [31, 29],
        [32.6, 23],
        [30.4, 19],
        [32.8, 13],
        [34, 10.3],
        [37, 10.5],
        [36.8, 3],
        [35.2, -2],
        [36, -6],
        [36.8, -2],
        [39.5, -0.3],
        [41.3, 2.2],
        [43.2, 3.3],
      ],
    },
    {
      'kind': 'land',
      'area': [
        [38.1, 12.6],
        [38.2, 15.4],
        [36.8, 15.1],
      ],
    },
    {
      'kind': 'land',
      'area': [
        [41, 9],
        [40.8, 9.7],
        [39.1, 9.5],
        [39.1, 8.5],
      ],
    },
    {
      'kind': 'land',
      'area': [
        [42.9, 9.4],
        [41.5, 9.2],
        [42.2, 8.6],
      ],
    },
    {
      'kind': 'water',
      'area': [
        [30, 32.5],
        [28, 34.4],
        [26, 35.2],
        [26, 33.9],
        [28.6, 32.8],
      ],
    },
    {
      'kind': 'hills',
      'name': 'Alps',
      'label': [47.2, 11.5],
      'area': [
        [44.4, 6.3],
        [46.2, 6],
        [47.6, 10],
        [47.4, 14],
        [46.2, 13],
        [46, 9.4],
      ],
    },
  ],
  'stops': [
    {
      'when': 'Wednesday evening',
      'hour': 'night',
      'thing': 'clock',
      'name': 'London',
      'by': 'train',
      'text':
          'Phileas Fogg bets he can circle the world, and leaves that same night.',
      'wet': 'It’s raining in London. Nobody’s surprised.',
      'lat': 51.5,
      'lon': -.13,
    },
    {
      'when': 'Thursday morning',
      'hour': 'dawn',
      'thing': 'lantern',
      'name': 'Paris',
      'by': 'train',
      'text': 'He stays a little over an hour.',
      'lat': 48.86,
      'lon': 2.35,
    },
    {
      'when': 'Friday morning',
      'hour': 'day',
      'thing': 'train',
      'name': 'Turin',
      'by': 'train',
      'text': 'Over the Alps by Mont Cenis, still on time.',
      'lat': 45.07,
      'lon': 7.69,
    },
    {
      'when': 'Saturday afternoon',
      'hour': 'dusk',
      'thing': 'ship',
      'name': 'Brindisi',
      'by': 'ship',
      'text': 'He boards the Mongolia an hour after he arrives.',
      'lat': 40.64,
      'lon': 17.94,
    },
    {
      'when': 'The next Wednesday',
      'hour': 'day',
      'thing': 'key',
      'name': 'Suez',
      'text': 'On schedule. A detective is waiting on the quay.',
      'lat': 29.97,
      'lon': 32.55,
    },
  ],
};

Future<void> playRoute(MockAgent agent) async {
  final book = otherBook ? _fogg : _whitby;
  const go = 'Show me the whole way';
  hear(agent, (said) async {
    final wet = said.contains('rain');
    agent
      ..put(_page, '/wet', wet)
      ..update(_page, [
        askBar([
          if (wet) 'Bring the sun back' else 'What if it rains?',
          go,
        ], 'Change the plan'),
      ]);
    if (said != go) return;
    for (var i = 0; i <= 50; i++) {
      agent.put(_page, '/day', i / 50);
      if (!await agent.wait(190)) return;
    }
  });
  agent.open(
    _page,
    [
      fullPage(
        '${book['title']}',
        ['route'],
        note: '${book['note']}',
        dock: ['ask'],
      ),
      part('route', 'DayRoute', {
        for (final key in ['stops', 'terrain', 'ground', 'day', 'wet'])
          key: at('/$key'),
      }),
      askBar(['What if it rains?', go], 'Change the plan'),
    ],
    {...book, 'day': 0, 'wet': false, 'said': ''},
  );
}
