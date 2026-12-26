import 'package:wordperch_playground/data/api.dart';

import 'server_inventory.dart';

Json tidySide(
  String id,
  String name,
  int books, [
  List<String> titles = const [],
]) => {
  'id': id,
  'name': name,
  'books': books,
  'covers': <String>[],
  'titles': titles,
};

Json suggestion(
  String id,
  List<Json> sides, {
  String about = 'author',
  String certainty = 'likely',
  List<Json> why = const [],
}) => {
  'id': id,
  'about': about,
  'certainty': certainty,
  'sides': sides,
  'stays': sides.first['id'],
  'why': why,
};

Json tidyStep(
  String id,
  String name,
  List<String> names, {
  String about = 'author',
  bool apart = false,
}) => {
  'id': id,
  'about': about,
  'outcome': apart ? 'apart' : 'joined',
  'name': name,
  'names': names,
  'books': apart ? 0 : 4,
  'at': 1766600000,
};

Json tidy({List<Json> suggestions = const [], List<Json> done = const []}) => {
  'suggestions': suggestions,
  'done': done,
};

final zola = suggestion(
  'spelling-zola',
  certainty: 'spelling',
  [
    tidySide('a1', 'Émile Zola', 6),
    tidySide('a2', 'Emile Zola', 1),
    tidySide('a3', 'ZOLA, EMILE', 1),
  ],
  why: [
    {'kind': 'spelling'},
  ],
);
final bronte = suggestion('spelling-bronte', certainty: 'spelling', [
  tidySide('a4', 'Charlotte Brontë', 3),
  tidySide('a5', 'Charlotte Bronte', 1),
]);
final linden = suggestion(
  'linden',
  [
    tidySide('a6', 'Mae Linden', 5, [
      'The Far Bank',
      'Low Water',
      'Night Boats',
    ]),
    tidySide('a7', 'M. Linden', 1, ['The Glass Quay']),
  ],
  why: [
    {'kind': 'source', 'source': 'Hello Facts'},
    {'kind': 'shortened'},
  ],
);
final park = suggestion(
  'park',
  certainty: 'guess',
  [tidySide('a8', 'Jo Park', 2), tidySide('a9', 'J. Park', 1)],
  why: [
    {'kind': 'shortened'},
  ],
);
final harbour = suggestion(
  'harbour',
  about: 'series',
  [
    tidySide('s1', 'The Harbour Novels', 5),
    tidySide('s2', 'Harbour Novels (Linden)', 1),
  ],
  why: [
    {'kind': 'name'},
    {'kind': 'author'},
    {'kind': 'fills', 'number': 4},
  ],
);

final everySuggestion = [zola, bronte, linden, park, harbour];
final someDone = [
  tidyStep('d1', 'Leo Tolstoy', ['Leo Tolstoy', 'Tolstoy, Leo']),
  tidyStep(
    'd2',
    'High Places',
    ['High Places', 'High Places Guides'],
    about: 'series',
    apart: true,
  ),
];

Json matchSide(String id, {bool recording = false}) => {
  'work': id,
  'title': 'The Salt Road',
  'library': recording ? 'Audiobooks' : 'Books',
  'writers': ['Mae Linden'],
  if (recording) 'recording': true,
};

Json bookMatches({
  List<Json> suggestions = const [],
  List<Json> decisions = const [],
  List<Json> links = const [],
}) => {'suggestions': suggestions, 'links': links, 'decisions': decisions};

Json linked(String copy, String title, {String joined = 'Kavita'}) => {
  'work': 'w-$copy',
  'copy': copy,
  'title': title,
  'library': 'Books',
  'joined': joined,
  'link': 'hash',
  'linkedAt': 1767214800,
};

final saltRoads = <String, Object?>{
  'a': matchSide('t'),
  'b': matchSide('r', recording: true),
  'reason': 'title_and_author',
  'sameLibrary': false,
};

ServerScenario _page(
  String name,
  Json found, [
  List<String> inside = const [],
  Json? books,
]) => ServerScenario(
  'Tidy up: $name',
  {'GET admin/tidy': found, 'GET admin/works/matches': books ?? bookMatches()},
  path: const ['admin', 'libraries'],
  inside: ['Tidy up', ...inside],
);

final tidyScenarios = [
  _page('a list', tidy(suggestions: everySuggestion, done: someDone)),
  _page('only what was done', tidy(done: someDone)),
  _page('which name', tidy(suggestions: everySuggestion), [
    'Mae Linden and M. Linden',
  ]),
  _page('the same book', tidy(), [
    'The Salt Road',
  ], bookMatches(suggestions: [saltRoads])),
  _page(
    'joined by itself',
    tidy(),
    const [],
    bookMatches(
      links: [
        linked('c1', 'The Brass Hour'),
        linked('c2', 'Low Water', joined: 'Books'),
      ],
    ),
  ),
];
