import '../data/api.dart';

class SampleMarket {
  static const _terms = 'https://example.test/terms';
  static const _permissions = <String>[];
  final _items = <Json>[
    _ai(
      'wordperch-codex',
      'chatgpt',
      'ChatGPT',
      'Ask about your books with your ChatGPT plan',
      ('codex', 'Codex', 'OpenAI', 'codex'),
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
      ('claude', 'Claude Code', 'Anthropic', 'claude'),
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
      ('opencode', 'OpenCode', 'Anomaly', 'openrouter'),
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
      'state': 'INSTALLED',
      'installed': '1.0.0',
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
    {
      'kind': 'PROGRAM',
      'id': 'claude',
      'name': 'Claude',
      'icon': 'claude',
      'from': '2.1.4',
      'to': '2.1.9',
      'permissions': _permissions,
      'asks': <String>[],
      'terms': _terms,
      'automatic': true,
      'rejected': false,
      'later': false,
    },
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
      if (program is! Json || program['id'] == 'codex') continue;
      final version = program['id'] == 'claude' ? '2.1.4' : '2.1.9';
      item
        ..['state'] = 'INSTALLED'
        ..['installed'] = '1.0.0'
        ..['program'] = {...program, 'accepted': true, 'installed': version};
    }
  }

  Json? reply(String method, String path, Object? input) {
    final parts = path.split('/');
    if (parts[1] == 'plugin-updates') return _updates(method, parts, input);
    final id = parts.elementAtOrNull(2);
    if (id == null) {
      if (method != 'GET') return null;
      _advance();
      return {'items': _items, 'unread': <Json>[]};
    }
    final item = _items.where((item) => item['id'] == id).firstOrNull;
    if (item == null) return null;
    switch ((method, parts.elementAtOrNull(3))) {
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
      if (method == 'POST') {
        _available.removeWhere((one) => (one['asks'] as List).isEmpty);
        return {'started': <String>[], 'failed': <Json>[]};
      }
    } else if (method == 'POST' && parts.length == 5) {
      final id = parts[3];
      switch (parts[4]) {
        case 'update':
          _available.removeWhere((one) => one['id'] == id);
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
