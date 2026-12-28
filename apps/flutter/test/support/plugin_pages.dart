import 'package:flutter_test/flutter_test.dart';

import 'phone_pages.dart';

Map<String, Object?> _gone(
  String id,
  String name,
  String icon,
  String state,
  String problem,
) => {
  'id': id,
  'name': name,
  'icon': icon,
  'category': id == 'home.lab' ? 'OTHER' : 'LIBRARIES',
  'summary': '',
  'maker': id == 'home.lab' ? '' : 'WordPerch',
  'version': id == 'home.lab' ? '' : '1.0.0',
  'size': 0,
  'gets': <String>[],
  'know': <String>[],
  'sees': <String>[],
  'keeps': true,
  'missing': true,
  'permissions': <String>[],
  'reviewed': true,
  'state': state,
  'problem': problem,
  'asks': <String>[],
};

final pluginsRestored = {
  'items': [
    _gone(
      'wordperch-kavita',
      'Kavita',
      'kavita',
      'GET',
      'It isn’t on this server now. Its settings are still here.',
    ),
    _gone(
      'home.lab',
      'Home Lab',
      'plugin',
      'UNAVAILABLE',
      'This copy of WordPerch doesn’t include it. Add its file under Custom '
          'plugins. Its settings are still here.',
    ),
  ],
  'unread': <Object>[],
};

final pluginWaiting = {
  'items': [
    {
      'id': 'openlibrary',
      'name': 'Open Library',
      'icon': 'plugin',
      'category': 'BOOK_DETAILS',
      'summary': 'Finds publication years, subjects and page counts',
      'maker': 'WordPerch',
      'version': '2.0.1',
      'installed': '2.0.1',
      'size': 180000,
      'gets': ['Years, subjects and page counts for your books'],
      'know': <String>[],
      'sees': ['The titles and authors of your books'],
      'permissions': ['library:read', 'network:openlibrary.org', 'storage'],
      'reviewed': true,
      'state': 'NEEDS_APPROVAL',
      'asks': ['Keep its own data on your server'],
    },
  ],
  'unread': <Object>[],
};

final pluginUpdate = {
  'items': [
    {
      'id': 'wordperch-kavita',
      'name': 'Kavita',
      'icon': 'kavita',
      'category': 'LIBRARIES',
      'summary': 'Read the books on your Kavita server',
      'maker': 'WordPerch',
      'version': '1.1.0',
      'installed': '1.0.0',
      'size': 420000,
      'gets': [
        'Your Kavita library beside your other books',
        'Each reader sees what their own Kavita account allows',
      ],
      'know': ['It needs an administrator’s API key from Kavita.'],
      'sees': [
        'The books, covers and reading lists on the Kavita server you connect',
      ],
      'stops':
          'Its books won’t open until it’s back, except copies already saved '
          'on this server. Reading progress, notes, accounts and the '
          'library’s address are kept.',
      'permissions': ['service', 'library:provide'],
      'reviewed': true,
      'state': 'UPDATE',
      'asks': <String>[],
    },
  ],
  'unread': <Object>[],
};

PhonePage _page(
  String name,
  String section, [
  List<String> steps = const [],
  Map<String, Object> replies = const {},
]) => PhonePage(
  name,
  (tour) async {
    await tour.visit(['admin', section]);
    await tour.steps(steps);
  },
  replies: replies,
  admin: true,
);

Map<String, Object> _market(Object items) => {'GET admin/marketplace': items};

PhonePage _off(String name, String section, [List<String> steps = const []]) =>
    PhonePage(name, (tour) async {
      await tour.visit(['admin', 'plugins']);
      await tour.steps(['Kavita', 'Turn off']);
      await tour.tester.tap(find.text('Turn off').last);
      await tour.settle();
      await tour.visit(['admin', section]);
      await tour.steps(steps);
    }, admin: true);

final pluginPages = [
  _page('The Kavita plugin', 'plugins', ['Kavita']),
  _page('The S3 storage plugin', 'plugins', ['S3 storage']),
  _page('A plugin with an update', 'plugins', [
    'Kavita',
  ], _market(pluginUpdate)),
  _page('Turn off a plugin', 'plugins', ['Kavita', 'Turn off']),
  _page('Remove a plugin', 'plugins', ['Kavita', 'Remove']),
  _page('Plugins that wait for you', 'plugins', [], _market(pluginWaiting)),
  _page('A plugin that waits for you', 'plugins', [
    'Open Library',
  ], _market(pluginWaiting)),
  _page(
    'Plugins missing after a restore',
    'plugins',
    [],
    _market(pluginsRestored),
  ),
  _page('A missing plugin', 'plugins', ['Kavita'], _market(pluginsRestored)),
  _page('A plugin without its file', 'plugins', [
    'Home Lab',
  ], _market(pluginsRestored)),
  _page('Install a plugin for backups', 'backups', ['Copy backups to storage']),
  _off('A plugin that is off', 'plugins', ['Kavita']),
  _off('Libraries with their plugin off', 'libraries'),
  _off('Turn on a plugin for a library', 'libraries', ['Turn on']),
];
