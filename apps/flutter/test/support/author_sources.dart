import 'package:wordperch_playground/data/api.dart';

import 'server_inventory.dart';

const openLibraryHosts = ['openlibrary.org'];
const wikipediaHosts = ['www.wikidata.org', 'en.wikipedia.org'];

Json source(String id, String name, List<String> hosts, {bool on = false}) => {
  'id': id,
  'name': name,
  'on': on,
  'supplies': ['years'],
  'hosts': hosts,
};

Json authorSources(List<Json> people, {int found = 0, int waiting = 0}) => {
  'people': people,
  'books': <Json>[],
  'authors': {'total': 2400, 'waiting': waiting, 'found': found},
};

Json shopItem(
  String id,
  String name,
  List<String> hosts, {
  String state = 'GET',
  String? problem,
}) => {
  'id': id,
  'name': name,
  'icon': 'plugin',
  'category': 'BOOK_DETAILS',
  'summary': '',
  'maker': 'WordPerch',
  'version': '1.0.0',
  if (state != 'GET') 'installed': '1.0.0',
  'size': 1,
  'gets': <String>[],
  'know': <String>[],
  'sees': <String>[],
  'permissions': ['library:read', for (final host in hosts) 'network:$host'],
  'reviewed': true,
  'state': state,
  'problem': ?problem,
  'asks': <String>[],
};

Json shop(List<Json> items) => {'items': items, 'unread': <Object>[]};

ServerScenario authorPage(String name, Map<String, Object> replies) =>
    ServerScenario(
      'About your authors: $name',
      replies,
      path: const ['admin', 'libraries'],
      inside: const ['About your authors'],
    );

final authorScenarios = [
  authorPage('off', {
    'GET admin/sources': authorSources([
      source('openlibrary', 'Open Library', openLibraryHosts),
      source('wikipedia', 'Wikipedia', wikipediaHosts),
    ]),
  }),
  authorPage('on', {
    'GET admin/sources': authorSources(
      [
        source('openlibrary', 'Open Library', openLibraryHosts, on: true),
        source('wikipedia', 'Wikipedia', wikipediaHosts, on: true),
      ],
      found: 412,
      waiting: 1988,
    ),
  }),
  authorPage('one needs a look', {
    'GET admin/sources': authorSources([
      source('openlibrary', 'Open Library', openLibraryHosts, on: true),
    ], found: 2400),
    'GET admin/marketplace': shop([
      shopItem(
        'wikipedia',
        'Wikipedia',
        wikipediaHosts,
        state: 'FAILED',
        problem: 'Its file is damaged.',
      ),
    ]),
  }),
];
