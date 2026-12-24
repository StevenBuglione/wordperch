import '../data/api.dart';

class SampleFolders {
  final _inbox = <Json>[];
  final _entries = <String, List<Json>>{};
  int _sequence = 0;

  static const kinds = [
    {
      'id': 'kavita',
      'name': 'Kavita',
      'location': 'Server address',
      'example': 'https://books.example.org',
      'credential': 'Administrator API key',
      'accounts': true,
    },
    {
      'id': 'wasm:sample',
      'name': 'Sample provider',
      'location': 'Library address',
      'example': 'https://library.example.test',
      'credential': 'API key',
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
  ];

  Json upload(String name, int length) {
    final n = ++_sequence;
    _inbox.add({'name': name, 'bytes': length, 'stamp': 'sample-$n'});
    return {'ok': true};
  }

  Json _entry(String name) => {
    'id': 'example-${++_sequence}',
    'path': name,
    'digest': 'synthetic',
    'addedAt': 1,
    'changedAt': 1,
    'metadata': _original(name),
  };

  Json _original(String name) => {
    'title': name.split('.').first,
    'authors': ['Evelyn West'],
    'words': 24000,
    'series': null,
    'isbn': null,
    'publisher': null,
    'language': 'en',
    'cover': null,
  };

  Object? reply(String method, String path, Json input, Json data) {
    final rows = (data['libraries'] as List).cast<Json>();
    if (path == 'admin/libraries/folders') {
      return [
        for (final name in ['Archive', 'Reference'])
          {
            'directory': name,
            'writable': false,
            'scannedAt': null,
            'failure': null,
            'connection': rows
                .where((r) => r['location'] == name)
                .firstOrNull?['id'],
          },
      ];
    }
    if (path == 'admin/libraries/inbox') return _inbox;
    if (path == 'admin/libraries' && method == 'POST') {
      final id = 'demo-${++_sequence}';
      final entries = _entries[id] = <Json>[
        if (input['provider'] == 'folder') _entry('A passage home.epub'),
      ];
      rows.add({
        'id': id,
        'name': input['name'],
        'kind': input['provider'] == 'wasm:sample'
            ? 'Sample provider'
            : input['provider'],
        'accounts': input['provider'] == 'wasm:sample',
        'readerAccounts': input['readerAccounts'] == true,
        'state': 'connected',
        'first': false,
        'books': entries.length,
        'location': input['location'],
      });
      return data;
    }
    final parts = path.split('/');
    if (parts.length < 4) return null;
    final id = parts[2];
    final books = _entries[id];
    if (books == null) return null;
    if (parts[3] == 'file') {
      final item = _inbox
          .where(
            (e) => e['stamp'] == input['stamp'] && e['name'] == input['name'],
          )
          .firstOrNull;
      if (item == null) return null;
      _inbox.remove(item);
      books.add(_entry(item['name'] as String));
      return {'ok': true};
    }
    if (parts[3] == 'scan') {
      rows.firstWhere((row) => row['id'] == id)['books'] = books.length;
      return {
        'found': books.length,
        'indexed': books.length,
        'remaining': 0,
        'refused': 0,
        'removed': 0,
        'unchanged': 0,
      };
    }
    if (parts[3] == 'entries' && method == 'GET') return books;
    if (parts[3] == 'entries' && method == 'PUT') {
      final book = books.firstWhere((e) => e['id'] == parts.last);
      book['metadata'] = _original(book['path'] as String)
        ..addAll((input['correction'] as Json?) ?? {});
      return {'ok': true};
    }
    return null;
  }
}
