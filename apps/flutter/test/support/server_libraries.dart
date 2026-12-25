import 'server_inventory.dart';

Map<String, Object?> _library(
  String id,
  String name,
  String kind, {
  bool first = false,
  int? books,
  String state = 'connected',
  String? location,
  Map<String, Object?> more = const {},
}) => {
  'id': id,
  'name': name,
  'kind': kind,
  'location': location ?? 'https://$id.example.test',
  'first': first,
  'state': state,
  'books': books,
  ...more,
};

const _off = {'id': 'kavita', 'name': 'Kavita', 'state': 'OFF'};

const _kinds = [
  {
    'id': 'kavita',
    'name': 'Kavita',
    'location': 'Server address',
    'example': 'https://books.example.org',
    'credential': 'Administrator API key',
    'accounts': true,
  },
  {
    'id': 'managed',
    'name': 'WordPerch',
    'location': 'Folder name',
    'example': 'Books',
    'accounts': false,
  },
  {
    'id': 'folder',
    'name': 'Read-only folder',
    'location': 'Mounted folder name',
    'example': 'Archive',
    'accounts': false,
  },
  {
    'id': 'wasm:stump',
    'name': 'Stump',
    'location': 'Server address',
    'example': 'https://books.example.org',
    'credential': 'Administrator API key',
    'accounts': true,
  },
];

final _kavita = _library('kavita', 'Kavita', 'Kavita', first: true, books: 258);
final _family = _library(
  'member-family',
  'Family books',
  'managed',
  books: 214,
  location: 'family',
);
final _novels = _library(
  'member-novels',
  'Novels',
  'folder',
  books: 812,
  location: 'novels',
);

const _entry = {
  'id': 'lantern',
  'path': 'lantern.epub',
  'digest': 'synthetic',
  'addedAt': 1,
  'changedAt': 1,
  'metadata': {
    'title': 'The Lantern',
    'authors': ['Mara Quill'],
    'words': 24000,
    'series': null,
    'isbn': null,
    'publisher': null,
    'language': 'en',
    'cover': null,
  },
};

const _scanned = {
  'found': 1,
  'indexed': 1,
  'remaining': 0,
  'refused': 0,
  'removed': 0,
  'unchanged': 0,
};

ServerScenario _libraries(
  String name,
  List<Map<String, Object?>> libraries, {
  bool connected = true,
  Map<String, Object> more = const {},
}) => ServerScenario(
  'Libraries: $name',
  {
    'GET admin/libraries': {'libraries': libraries, 'kinds': _kinds},
    'GET admin/libraries/inbox': [
      {'name': 'quay.epub', 'bytes': 91000, 'stamp': 'sample'},
    ],
    for (final one in libraries) ...{
      'GET admin/libraries/${one['id']}/entries': [_entry],
      'POST admin/libraries/${one['id']}/scan': _scanned,
    },
    'GET admin/overview': {
      'version': '0.1',
      'readers': 2,
      'books': 1284,
      if (connected) 'kavitaOrigin': 'https://example.test',
    },
    ...more,
  },
  path: const ['admin', 'libraries'],
);

final libraryScenarios = [
  _libraries('three that answer', [_kavita, _family, _novels]),
  _libraries('a folder first', [_novels, _family], connected: false),
  _libraries('one with accounts of its own', [
    _kavita,
    _library(
      'member-attic',
      'Attic',
      'Stump',
      books: 42,
      more: const {
        'accounts': true,
        'readerAccounts': true,
        'linkedReaders': 1,
      },
    ),
  ]),
  _libraries('one needs attention', [
    _kavita,
    _library(
      'member-attic',
      'Attic',
      'Stump',
      state: 'unavailable',
      more: const {'accounts': true, 'linkedReaders': 0},
    ),
  ]),
  _libraries('the plugin is off', [
    {..._kavita, 'state': 'unavailable', 'plugin': _off},
    _family,
  ]),
  _libraries('one is paused', [
    _kavita,
    {..._family, 'state': 'disabled'},
  ]),
  _libraries('nothing yet', const [], connected: false),
];

const longLibrary =
    'Everything our grandparents kept in the house by the harbor';

const _longTitle =
    'A Complete and Unhurried History of the Lighthouses along the Northern '
    'Coast, with Maps';

const _titles = ['The Lantern', _longTitle, 'Quay', 'Salt and Paper'];

Map<String, Object?> _bookOf(int number) => {
  ..._entry,
  'id': 'book-$number',
  'path':
      'from the attic/second box/scanned by hand/untitled-manuscript-'
      '$number.epub',
  'metadata': {
    ..._entry['metadata']! as Map<String, Object?>,
    'title': '${_titles[number % _titles.length]} ${number + 1}',
    'authors': [
      if (number % 3 != 0) 'Mara Quill',
      if (number % 3 == 2) 'Bartholomew Featherstonehaugh-Ellingsworth',
    ],
  },
};

final libraryPageReplies = _libraries(
  'pages behind the rows',
  [
    _library(
      'member-harbor',
      longLibrary,
      'managed',
      books: 45,
      location: 'harbor',
    ),
    _library('member-attic', 'Attic', 'managed', books: 0, location: 'attic'),
  ],
  more: {
    'GET admin/libraries/member-harbor/entries': [
      for (var i = 0; i < 45; i++) _bookOf(i),
    ],
    'GET admin/libraries/member-attic/entries': <Object>[],
    'GET admin/libraries/inbox': [
      for (var i = 0; i < 14; i++)
        {
          'name': i.isEven
              ? 'quay-$i.epub'
              : 'A long name somebody gave to a file they found $i.epub',
          'bytes': 91000 + i * 1750000,
          'stamp': 'sample-$i',
        },
    ],
  },
).replies;

final Map<String, Object> nothingWaiting = {
  ...libraryPageReplies,
  'GET admin/libraries/inbox': <Object>[],
};
