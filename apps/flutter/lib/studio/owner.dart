import '../data/api.dart';

Object ownerData(String name) => switch (name) {
  'admin/overview' => {
    'kavitaOrigin': 'https://example.test',
    'version': '0.1',
    'books': 13,
    'readers': 2,
    'devices': 1,
    'health': {'memoryPercent': 30},
  },
  'admin/libraries' => {
    'libraries': [
      {
        'id': 'a',
        'first': true,
        'name': 'Kavita',
        'location': 'https://example.test',
      },
      for (final id in ['b', 'c'])
        {
          'id': id,
          'name': 'Extra $id',
          'location': 'https://example.test',
          'accounts': true,
        },
    ],
  },
  'admin/home' => {
    'themes': [
      {'id': 'a', 'title': 'Autumn', 'window': 'Oct 1–31'},
    ],
    'today': {'day': '2026-11-01'},
    'tomorrow': {'day': '2026-11-02'},
  },
  'admin/readers' => {
    'readers': [
      {'id': 'user', 'name': 'A reader', 'active': true},
    ],
  },
  'admin/sign-in' => {
    'source': 'environment',
    'name': 'Identity',
    'groups': [
      {'group': 'Family'},
    ],
  },
  'admin/intelligence/usage' || 'metadata/schedules' => <Json>[],
  'admin/settings' => {
    'name': 'Studio',
    'readerOpenCode': {'on': false, 'fixed': true},
    'claudeOffered': true,
  },
  'admin/plugins' => {
    'plugins': [
      {
        'id': 'book',
        'name': 'Catalog',
        'status': 'AWAITING_APPROVAL',
        'permissions': ['text:read'],
      },
    ],
  },
  'admin/feedback' => {
    'items': [
      {
        'id': 'f',
        'reader': 'Test',
        'state': 'new',
        'body': 'The book list needs a refresh.',
      },
    ],
  },
  _ => <String, dynamic>{},
};
