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
