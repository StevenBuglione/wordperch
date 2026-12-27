import '../data/api.dart';

class SampleMarket {
  static const kavita = 'wordperch-kavita';
  static const storage = 's3-storage';
  static const voice = 'wordperch-realtime';
  static const _terms = 'https://example.test/terms';
  static const _permissions = <String>[];
  final _items = <Json>[
    _ai(
      'wordperch-codex',
      'chatgpt',
      'ChatGPT',
      'Ask about your books with your ChatGPT plan',
      ('codex', 'ChatGPT', 'OpenAI', 'codex'),
      gets: [
        'Explanations, chats, recaps and quizzes from ChatGPT',
        'Live voice conversations about what you’re reading',
      ],
      know: [
        'It uses your own ChatGPT plan. WordPerch charges nothing.',
        'Only the person who installs it can use it for now.',
      ],
    ),
    _ai(
      'wordperch-claude',
      'claude',
      'Claude',
      'Ask about your books with your Claude plan',
      ('claude', 'Claude', 'Anthropic', 'claude'),
      gets: ['Explanations, chats, recaps and quizzes from Claude'],
      know: [
        'Each reader signs in with their own Claude account. WordPerch charges nothing.',
      ],
    ),
    _ai(
      'wordperch-opencode',
      'openrouter',
      'OpenRouter / API keys',
      'Free and paid models with your own key',
      ('opencode', 'OpenRouter', 'Anomaly', 'openrouter'),
      gets: ['Explanations, chats, recaps and quizzes from many models'],
      know: ['Each reader adds their own OpenRouter key.'],
    ),
    _plain(
      'wordperch-stump',
      'stump',
      'Stump',
      'LIBRARIES',
      'Read the books on your Stump server',
      gets: ['Your Stump library beside your other books'],
      know: ['Add the library under Libraries once this is installed.'],
    ),
    {
      ..._plain(
        'openlibrary',
        'open_library',
        'Open Library',
        'BOOK_DETAILS',
        'Publication years, subjects and page counts',
        gets: ['Suggested details for books that are missing them'],
        know: ['It is free and needs no account.'],
      ),
      'state': 'INSTALLED',
      'installed': '1.0.0',
    },
    {
      ..._plain(
        'wordperch-music-files',
        'music',
        'Music files',
        'OTHER',
        'Play your own music while you read',
        gets: ['Albums, playlists and songs from folders on your server'],
        know: ['It plays MP3, M4A, FLAC, WAV, Ogg and Opus files.'],
      ),
      'sees': [
        'The files in the folders you choose. It can’t change them, and nothing leaves your server.',
      ],
      'data': null,
      'keeps': true,
      'permissions': ['storage', 'folders:read'],
      'state': 'INSTALLED',
      'installed': '1.0.0',
    },
    {
      ..._plain(
        kavita,
        'kavita',
        'Kavita',
        'LIBRARIES',
        'Read the books on your Kavita server',
        gets: [
          'Your Kavita library beside your other books',
          'Each reader sees what their own Kavita account allows',
        ],
        know: [
          'It works with Kavita 0.9.1.4 and needs an administrator’s API key from it.',
          'Add the library under Libraries once this is installed.',
        ],
      ),
      'sees': [
        'The books, covers and reading lists on the Kavita server you connect',
      ],
      'stops':
          'Its books won’t open until it’s back, except copies already saved on this server. Reading progress, notes, accounts and the library’s address are kept.',
      'data': null,
      'state': 'INSTALLED',
      'installed': '1.0.0',
    },
    {
      ..._plain(
        storage,
        's3_storage',
        'S3 storage',
        'OTHER',
        'Keeps encrypted copies of your backups away from home',
        gets: [
          'A copy of every new backup in Amazon S3 or a compatible storage service',
          'A way back if the server is lost',
        ],
        know: [
          'You need a bucket and a key from your storage provider, who may charge for it.',
          'Set it up under Backups, in Copies elsewhere.',
        ],
      ),
      'sees': [
        'Encrypted copies of the server’s backups. Only your recovery key opens them.',
      ],
      'stops':
          'New backups won’t be copied. The copies already made stay where they are, and so do the storage’s details.',
      'data': null,
    },
    {
      ..._plain(
        voice,
        'voice_service',
        'Your own voice service',
        'VOICES',
        'Talk about your books through a voice server you choose',
        gets: ['Live voice conversations about what you’re reading'],
        know: [
          'You need a voice server of your own, or an account with a compatible voice service.',
          'You connect it on this page, with its address and key.',
        ],
      ),
      'sees': ['What you say or type, and the passage on your screen'],
      'stops':
          'Live voice through it stops. The voice service’s address and key are kept.',
    },
  ];
  final _reads = <String, int>{};
  bool _automatic = false;
  final _available = <Json>[
    {
      'kind': 'PLUGIN',
      'id': 'openlibrary',
      'name': 'Open Library',
      'icon': 'open_library',
      'from': '1.0.0',
      'to': '1.1.0',
      'permissions': _permissions,
      'asks': ['Connect to covers.openlibrary.org'],
      'automatic': false,
      'rejected': false,
      'later': false,
    },
    _update('wordperch-codex', 'ChatGPT', 'chatgpt', '1.1.0', '1.1.2'),
    _update(
      'wordperch-opencode',
      'OpenRouter / API keys',
      'openrouter',
      '1.1.0',
      '1.1.1',
    ),
  ];
  final _recent = <Json>[
    {
      'kind': 'PLUGIN',
      'id': 'wordperch-music-files',
      'name': 'Music files',
      'icon': 'music',
      'to': '1.0.0',
      'how': 'AUTOMATIC',
      'at': 1798020000,
      'canGoBack': false,
    },
    {
      'kind': 'PLUGIN',
      'id': 'wordperch-stump',
      'name': 'Stump',
      'icon': 'stump',
      'from': '1.0.0',
      'to': '1.0.1',
      'how': 'OWNER',
      'at': 1798000000,
      'canGoBack': true,
    },
  ];

  static Json _update(
    String id,
    String name,
    String icon,
    String from,
    String to,
  ) => {
    'kind': 'PLUGIN',
    'id': id,
    'name': name,
    'icon': icon,
    'from': from,
    'to': to,
    'permissions': _permissions,
    'asks': <String>[],
    'terms': _terms,
    'automatic': true,
    'rejected': false,
    'later': false,
  };

  static Json _plain(
    String id,
    String icon,
    String name,
    String category,
    String summary, {
    required List<String> gets,
    required List<String> know,
  }) => {
    'id': id,
    'name': name,
    'icon': icon,
    'category': category,
    'summary': summary,
    'maker': 'WordPerch',
    if (id == 'wordperch-stump')
      'release': {
        'source': 'Reading room',
        'signer': 'a3f759c674fbba32',
        'channel': 'stable',
        'digest': 'sha256:${'61' * 32}',
        'receipt': 'studio-stump',
      },
    'version': '1.0.0',
    'size': 214000,
    'gets': gets,
    'know': know,
    'sees': ['The titles and authors of your books'],
    'data': {
      'sends': 'Titles and authors',
      'to': name,
      'kept': 'Nothing is kept',
      'paidBy': 'NOBODY',
      'signIn': 'NONE',
    },
    'permissions': _permissions,
    'reviewed': true,
    'state': 'GET',
    'asks': <String>[],
  };

  static Json _ai(
    String id,
    String icon,
    String name,
    String summary,
    (String, String, String, String) program, {
    required List<String> gets,
    required List<String> know,
  }) => {
    ..._plain(id, icon, name, 'AI', summary, gets: gets, know: know),
    'size': 61000,
    'sees': ['Your question and the passages it needs'],
    'data': {
      'sends': 'Your question and the passages it needs',
      'to': program.$3,
      'kept': 'Your plan’s terms and privacy settings apply',
      'paidBy': 'READER',
      'signIn': 'READER',
    },
    'program': {
      'id': program.$1,
      'name': program.$2,
      'vendor': program.$3,
      'provider': program.$4,
      'terms': _terms,
      'accepted': false,
      'version': '2.1.9',
    },
  };

  static Json _progress(int read) {
    const names = ['PLUGIN', 'DOWNLOAD', 'PREPARE', 'CHECK', 'SIGN_IN'];
    final now = read < 6 ? 1 : (read - 6) ~/ 2 + 2;
    return {
      'steps': [
        for (final (i, name) in names.indexed)
          {
            'step': name,
            'state': i < now
                ? 'DONE'
                : i == now
                ? 'NOW'
                : 'WAITING',
          },
      ],
      if (now == 1) ...{'received': 24000000 * read, 'total': 143000000},
    };
  }

  static const _stopped = {
    'steps': [
      {'step': 'PLUGIN', 'state': 'DONE'},
      {'step': 'DOWNLOAD', 'state': 'STOPPED'},
    ],
    'problem':
        'The download from Anomaly didn’t finish. Check this server’s internet connection, then try again. The version you have still works.',
  };
  final _tried = <String>{};

  Json? _itemOf(Object? id) =>
      _items.where((item) => item['id'] == id).firstOrNull;

  Json? need(String id) {
    final item = _itemOf(id)!;
    return item['state'] == 'INSTALLED'
        ? null
        : {
            for (final key in ['id', 'name', 'state']) key: item[key],
          };
  }

  Json? turn(String id, String verb) {
    final (from, to) = verb == 'enable'
        ? ('OFF', 'INSTALLED')
        : ('INSTALLED', 'OFF');
    final item = _itemOf(id);
    if (item == null || item['state'] != from) return null;
    item['state'] = to;
    return {
      'id': id,
      'name': item['name'],
      'status': verb == 'enable' ? 'ACTIVE' : 'DISABLED',
      'permissions': item['permissions'],
    };
  }

  void _begin(Json one) {
    _reads['update ${one['id']}'] = 0;
    one['progress'] = _progress(0);
    if (_itemOf(one['id']) case final item? when item['program'] != null) {
      item
        ..['state'] = 'INSTALLING'
        ..['progress'] = one['progress'];
    }
  }

  void _advanceUpdates() {
    for (final one in [..._available]) {
      final id = one['id'] as String;
      final read = _reads['update $id'];
      if (read == null) continue;
      final item = _itemOf(id);
      if (read < 9) {
        _reads['update $id'] = read + 1;
        one['progress'] = _progress(read + 1);
        if (item?['state'] == 'INSTALLING') item?['progress'] = one['progress'];
        if (id != 'wordperch-opencode' || read < 3 || !_tried.add(id)) continue;
        _reads.remove('update $id');
        one['progress'] = _stopped;
        item
          ?..remove('progress')
          ..['state'] = 'UPDATE'
          ..['problem'] = _stopped['problem'];
        continue;
      }
      _reads.remove('update $id');
      _available.remove(one);
      final program = item?['program'];
      item
        ?..remove('progress')
        ..remove('problem')
        ..['state'] = 'INSTALLED'
        ..['installed'] = one['to'];
      if (program is Json) program['installed'] = program['version'];
      _recent.insert(0, {
        for (final key in ['kind', 'id', 'name', 'icon', 'from', 'to'])
          key: one[key],
        'how': 'OWNER',
        'at': DateTime.now().millisecondsSinceEpoch ~/ 1000,
        'canGoBack': true,
      });
    }
  }

  void _advance() {
    for (final item in _items) {
      if (item['state'] != 'INSTALLING') continue;
      final id = item['id'] as String;
      final read = _reads.update(id, (n) => n + 1, ifAbsent: () => 0);
      if (read < 10) {
        item['progress'] = _progress(read);
        continue;
      }
      item
        ..remove('progress')
        ..['state'] = 'INSTALLED';
      final program = item['program'];
      if (program is Json) program['installed'] = program['version'];
    }
  }

  SampleMarket() {
    for (final item in _items) {
      final program = item['program'];
      if (program is! Json || program['id'] == 'claude') continue;
      item
        ..['state'] = 'UPDATE'
        ..['installed'] = '1.1.0'
        ..['version'] = item['id'] == 'wordperch-codex' ? '1.1.2' : '1.1.1'
        ..['program'] = {...program, 'accepted': true, 'installed': '2.1.4'};
    }
  }

  Json? reply(String method, String path, Object? input) {
    final parts = path.split('/');
    if (parts[1] == 'plugin-updates') return _updates(method, parts, input);
    final id = parts.elementAtOrNull(2);
    if (id == null) {
      if (method != 'GET') return null;
      _advance();
      _advanceUpdates();
      return {'items': _items, 'unread': <Json>[]};
    }
    final item = _items.where((item) => item['id'] == id).firstOrNull;
    if (item == null) return null;
    switch ((method, parts.elementAtOrNull(3))) {
      case ('POST', 'get') when item['state'] == 'UPDATE':
        _available.where((one) => one['id'] == id).forEach(_begin);
      case ('POST', 'cancel') when _reads.remove('update $id') != null:
        item
          ..remove('progress')
          ..['state'] = 'UPDATE';
        for (final one in _available) {
          if (one['id'] == id) one.remove('progress');
        }
      case ('POST', 'get'):
        final program = item['program'] is Json;
        item
          ..['installed'] = item['version']
          ..['state'] = program ? 'INSTALLING' : 'INSTALLED';
        _reads[id] = 0;
        if (program) item['progress'] = _progress(0);
      case ('POST', 'cancel') || ('DELETE', null):
        item
          ..remove('progress')
          ..remove('installed')
          ..['state'] = 'GET';
      default:
        return null;
    }
    return item;
  }

  Json? _updates(String method, List<String> parts, Object? input) {
    if (parts.length == 2) {
      if (method == 'PUT' && input is Json) {
        _automatic = input['automatic'] == true;
      }
      if (method == 'GET') _advanceUpdates();
      if (method == 'POST') {
        _available
            .where((one) => (one['asks'] as List).isEmpty)
            .forEach(_begin);
        return {'started': <String>[], 'failed': <Json>[]};
      }
    } else if (method == 'POST' && parts.length == 5) {
      final id = parts[3];
      switch (parts[4]) {
        case 'update':
          _available.where((one) => one['id'] == id).forEach(_begin);
        case 'later':
          for (final one in _available) {
            if (one['id'] == id) one['later'] = true;
          }
        case 'back':
          for (final one in _recent) {
            if (one['id'] != id) continue;
            one
              ..['how'] = 'WENT_BACK'
              ..['to'] = one['from']
              ..['canGoBack'] = false;
          }
        default:
          return null;
      }
    }
    return {
      'automatic': _automatic,
      'available': _available,
      'recent': _recent,
    };
  }
}
