import '../data/api.dart';
import 'music/folders.dart';
import 'sample_address.dart';
import 'sample_folders.dart';
import 'sample_market.dart';
import 'sample_plugins.dart';
import 'sample_updates.dart';
import 'sample_upkeep.dart';

Object ownerData(String name) => switch (name) {
  'admin/overview' => <String, dynamic>{
    'kavitaOrigin': 'https://example.test',
    'version': '0.1',
    'books': 13,
    'readers': 2,
    'devices': 1,
    'pluginsWaiting': 1,
    'health': {'memoryPercent': 30},
  },
  'admin/libraries' => <String, dynamic>{
    'kinds': SampleFolders.kinds,
    'libraries': <Json>[
      {
        'id': 'a',
        'first': true,
        'name': 'Kavita',
        'location': 'https://example.test',
        'kind': 'Kavita',
        'state': 'connected',
      },
      for (final id in ['b', 'c'])
        {
          'id': id,
          'name': id == 'b' ? 'Family stories' : 'Research archive',
          'location': 'https://$id.example.test',
          'kind': id == 'b' ? 'Kavita' : 'Sample provider',
          'state': id == 'b' ? 'connected' : 'unavailable',
          'readerAccounts': true,
          'first': false,
          'linkedReaders': id == 'b' ? 1 : 0,
          'books': id == 'b' ? 42 : null,
          'accounts': true,
        },
    ],
  },
  'admin/home' => <String, dynamic>{
    'themes': <Json>[
      {'id': 'a', 'off': false, 'title': 'Autumn', 'window': 'Oct 1–31'},
    ],
    'holidays': true,
    'dates': <Json>[
      {
        'id': 'date-club',
        'title': 'Book club',
        'starts': '2027-03-12',
        'ends': '2027-03-12',
        'words': <String>[],
        'yearly': false,
        'off': false,
      },
      {
        'id': 'date-birthday',
        'title': 'Ada’s birthday',
        'starts': '1990-05-04',
        'ends': '1990-05-04',
        'words': <String>[],
        'yearly': true,
        'off': false,
      },
    ],
    'today': {'day': '2026-11-01'},
    'tomorrow': {'day': '2026-11-02'},
  },
  'admin/readers' => <String, dynamic>{
    'invited': <String>[],
    'readers': <Json>[
      {'id': 'owner', 'name': 'Alex', 'active': true, 'role': 'admin'},
      {'id': 'user', 'name': 'A reader', 'active': true, 'role': 'reader'},
      {
        'id': 'sam',
        'name': 'Sam',
        'active': true,
        'role': 'reader',
        'wordPerchAccount': true,
      },
    ],
  },
  'admin/readers/user/permissions' => <String, dynamic>{
    'permissions': <String, dynamic>{
      'download': true,
      'upload': true,
      'metadata': true,
      'intelligence': true,
    },
    'setBy': 'owner',
  },
  'admin/sign-in' => <String, dynamic>{
    'source': 'environment',
    'name': 'Identity',
    'groups': [
      {'group': 'Family'},
    ],
  },
  'admin/intelligence/usage' || 'metadata/schedules' => <Json>[],
  'admin/jobs' => <String, dynamic>{
    'jobs': <Json>[
      {
        'id': 'scan',
        'title': 'Refresh sample library',
        'state': 'running',
        'done': 8,
        'total': 13,
        'actions': ['cancel'],
      },
      {
        'id': 'cover',
        'title': 'Load sample covers',
        'state': 'failed',
        'advice': 'The sample library was unavailable.',
        'actions': ['retry'],
      },
      {'id': 'index', 'title': 'Index sample chapters', 'state': 'done'},
    ],
  },
  'admin/settings' => <String, dynamic>{
    'name': 'Studio',
    'readerOpenCode': {'on': false, 'fixed': true},
    'claudeOffered': true,
  },
  'admin/voice' => <String, dynamic>{
    'address': '',
    'hasKey': false,
    'hasCertificate': false,
    'model': '',
    'voices': <String>[],
    'agents': <Json>[],
    'ownerVoices': <Json>[
      {
        'id': 'sample-antigravity',
        'name': 'Antigravity',
        'provider': 'Google',
        'reason':
            "The company's terms don't mention starting this voice from WordPerch, so only the person who runs this server can use it.",
        'points': [
          'While you talk, your voice goes to the company. WordPerch saves what you both say in your chat, but never the sound.',
          'WordPerch starts the voice by typing a command into the program for you.',
          'The company could suspend your access because of it.',
          'People at the company may review what you say and the answers.',
        ],
        'version': '1',
        'on': false,
        'yours': false,
      },
    ],
  },
  'admin/feedback' => <String, dynamic>{
    'items': <Json>[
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

class SampleOwner {
  final plugins = SamplePlugins();
  final market = SampleMarket();
  final folders = SampleFolders();
  final musicFolders = SampleMusicFolders();
  late final upkeep = SampleUpkeep(
    storagePlugin: () => market.need(SampleMarket.storage),
  );
  final address = SampleAddress();
  final updates = SampleUpdates();
  String? _match;
  final _keys = <Json>[];
  static const _agentCode = 'BCDF2345';
  bool _agentAnswered = false;
  final _pages = <String, Object>{};
  Object _read(String path) => _pages.putIfAbsent(path, () => ownerData(path));
  Json _page(String path) => _read(path) as Json;
  int _number = 0;
  int get _now => DateTime.now().millisecondsSinceEpoch ~/ 1000;

  Object? reply(String method, String path, Object? input) {
    if (path == 'admin/setup' && method == 'POST') {
      final action = input is Json ? input['action'] : null;
      if (action != 'dismiss' && action != 'resume') return null;
      return _page(path)..['dismissed'] = action == 'dismiss';
    }
    if (path == 'admin/works/matches' && method == 'GET') {
      const pair = {
        'a': {
          'work': 'story',
          'title': 'The River Gate',
          'library': 'Family stories',
          'writers': ['Mae Linden'],
        },
        'b': {
          'work': 'archive',
          'title': 'The River Gate',
          'library': 'Research archive',
          'writers': ['Mae Linden'],
        },
      };
      return {
        'suggestions': [
          if (_match == null)
            {...pair, 'reason': 'title_and_author', 'sameLibrary': false},
        ],
        'links': <Json>[],
        'decisions': [
          if (_match != null) {...pair, 'decision': _match, 'decidedAt': _now},
        ],
      };
    }
    if (path == 'admin/works/decisions' && method == 'POST' && input is Json) {
      _match = input['same'] == true ? 'same' : 'different';
      return {};
    }
    if (path == 'admin/works/decisions/story/archive' && method == 'DELETE') {
      _match = null;
      return {};
    }
    if (path.startsWith('admin/marketplace') ||
        path.startsWith('admin/plugin-updates')) {
      return market.reply(method, path, input);
    }
    if (musicFolders.reply(method, path, input) case final given?) return given;
    if (path.split('/') case [
      'admin',
      'plugins',
      final id,
      final verb,
    ] when method == 'POST') {
      if (market.turn(id, verb) case final turned?) return turned;
    }
    if (path.startsWith('admin/plugins') ||
        path == 'admin/plugin-developer' ||
        path.startsWith('admin/plugin-registries')) {
      return plugins.reply(method, path, input);
    }
    if (path == 'admin/keys' && method == 'GET') return {'keys': _keys};
    if (path.startsWith('admin/libraries') && input is Json) {
      final result = folders.reply(
        method,
        path,
        input,
        _page('admin/libraries'),
      );
      if (result != null) return result;
    }
    if (upkeep.reply(method, path) case final answer?) return answer;
    if (address.reply(method, path, input) case final answer?) return answer;
    if (updates.reply(method, path, input) case final answer?) return answer;
    if (method == 'GET' && path == 'admin/libraries') return _shelves();
    if (method == 'GET' && path == 'admin/voice') {
      return {..._page(path), 'plugin': market.need(SampleMarket.voice)};
    }
    if (method == 'GET') return _read(path);
    if (path == 'admin/sign-in/groups' && method == 'PUT' && input is List) {
      return _page('admin/sign-in')..['groups'] = input;
    }
    if (input is! Json) return null;
    if (path == 'admin/account-invitations' && method == 'POST') {
      final readers = (_page('admin/readers')['readers'] as List).cast<Json>();
      final known = readers
          .where((r) => r['id'] == input['readerId'])
          .firstOrNull;
      final username = input['username'] ?? known?['name'];
      if (known == null) {
        readers.add({
          'name': username,
          'id': 'sample-${++_number}',
          'active': true,
          'wordPerchAccount': true,
          'role': 'reader',
        });
      }
      return {
        'code': 'STUDIO-INVITE-${++_number}',
        'username': username,
        'expiresAt': _now + 3600,
      };
    }
    if (path == 'admin/agent-requests/review' && method == 'POST') {
      return input['code'] == _agentCode && !_agentAnswered
          ? {'id': 'agent-1', 'name': 'Agent on study', 'expiresAt': _now + 600}
          : null;
    }
    if (path.startsWith('admin/agent-requests/agent-1/') && method == 'POST') {
      _agentAnswered = true;
      if (path.endsWith('/approve')) {
        _keys.add({
          'id': 'key-${++_number}',
          'label': 'Agent on study',
          'hint': 'DEMO-$_number',
          'expiresAt': _now + (input['expiresInDays'] as int) * 86400,
        });
      }
      return {};
    }
    if (path == 'admin/keys' && method == 'POST') {
      final days = input['expiresInDays'] as int?;
      final key = <String, dynamic>{
        'id': 'key-${++_number}',
        'label': input['label'],
        'hint': 'DEMO-$_number',
        if (days != null && days > 0) 'expiresAt': _now + days * 86400,
      };
      _keys.add(key);
      return {...key, 'secret': 'STUDIO ONLY · DEMO-$_number'};
    }
    if (path.startsWith('admin/keys/') && method == 'DELETE') {
      final key = _keys
          .where((k) => k['id'] == path.split('/').last)
          .firstOrNull;
      if (key == null || key['revokedAt'] != null) return null;
      return key..['revokedAt'] = _now;
    }
    if (path.startsWith('admin/libraries')) {
      return _libraries(method, path, input);
    }
    if (path.startsWith('admin/home')) return _home(method, path, input);
    if (path.startsWith('admin/jobs/') && method == 'POST') return _jobs(path);
    if (path.startsWith('admin/voice/owner/')) {
      final page = _page('admin/voice');
      ((page['ownerVoices'] as List).first as Json)
        ..['on'] = input['on']
        ..['yours'] = input['on'];
      return page;
    }
    if (path == 'admin/settings' && method == 'PUT') {
      return _page(path)..addAll({
        for (final key in [
          'name',
          'signInCovers',
          'offlineCacheGb',
          'lending',
          'claudeOffered',
        ])
          if (input.containsKey(key)) key: input[key],
      });
    }
    if (path.startsWith('admin/readers/') &&
        path.endsWith('/permissions') &&
        (_page('admin/readers')['readers'] as List).cast<Json>().any(
          (r) => r['id'] == path.split('/')[2],
        )) {
      if (method == 'DELETE') return _page(path)..remove('permissions');
      if (method != 'PUT') return null;
      return _page(path)..['permissions'] = input;
    }
    if (path.startsWith('admin/readers/') &&
        path.endsWith('/role') &&
        method == 'PUT') {
      final page = _page('admin/readers');
      final readers = (page['readers'] as List).cast<Json>();
      final person = readers
          .where((r) => r['id'] == path.split('/')[2])
          .firstOrNull;
      final others = readers.where((r) => r != person && r['role'] == 'admin');
      if (person == null || input['role'] == 'reader' && others.isEmpty) {
        return null;
      }
      person['role'] = input['role'];
      return page;
    }
    if (path == 'admin/feedback/f' && method == 'PATCH' ||
        path == 'admin/feedback/f/reply' && method == 'POST') {
      final item = (_page('admin/feedback')['items'] as List).first as Json;
      if (method == 'PATCH') {
        item['state'] = input['state'];
      } else {
        item.addAll({
          'reply': input['body'],
          'replyUpTo': input['upToChapter'],
          'state': 'read',
        });
      }
      return item;
    }
    return null;
  }

  Json _shelves() {
    final page = _page('admin/libraries');
    final need = market.need(SampleMarket.kavita);
    return {
      ...page,
      for (final list in ['kinds', 'libraries'])
        list: [
          for (final row in (page[list] as List).cast<Json>())
            {
              ...row,
              if ('${row['kind'] ?? row['id']}'.toLowerCase() == 'kavita')
                'plugin': need,
            },
        ],
    };
  }

  Json? _libraries(String method, String path, Json input) {
    final data = _page('admin/libraries');
    final rows = (data['libraries'] as List).cast<Json>();
    if (path == 'admin/libraries/order' && method == 'PUT') {
      final ids = (input['ids'] as List).cast<String>();
      final extra = {
        for (final row in rows)
          if (row['first'] != true) row['id']: row,
      };
      if (ids.length != extra.length || !ids.toSet().containsAll(extra.keys)) {
        return null;
      }
      data['libraries'] = [rows.first, for (final id in ids) extra[id]!];
      return data;
    }
    final row = rows
        .where((e) => e['first'] != true && e['id'] == path.split('/').last)
        .firstOrNull;
    if (row == null) return null;
    if (method == 'DELETE') {
      rows.remove(row);
    } else if (method == 'PUT') {
      if (input.containsKey('readerAccounts') &&
          input['readerAccounts'] != row['readerAccounts']) {
        return null;
      }
      if (input['enabled'] case final bool enabled) {
        row['state'] = enabled ? 'connected' : 'disabled';
      }
    } else {
      return null;
    }
    return data;
  }

  Json? _home(String method, String path, Json input) {
    final data = _page('admin/home');
    final dates = (data.putIfAbsent('dates', () => <Json>[]) as List)
        .cast<Json>();
    if (path == 'admin/home/dates' && method == 'POST') {
      dates.add({
        'words': <String>[],
        'yearly': false,
        'off': false,
        ...input,
        'id': 'date-${++_number}',
      });
    } else if (path.startsWith('admin/home/dates/') && method == 'PUT') {
      final id = path.split('/').last;
      final date = dates.where((e) => e['id'] == id).firstOrNull;
      if (date == null) return null;
      date.addAll({...input, 'off': false});
    } else if (path.startsWith('admin/home/dates/') && method == 'DELETE') {
      dates.removeWhere((e) => e['id'] == path.split('/').last);
    } else if (path == 'admin/home' && method == 'PUT') {
      if (input['frozen'] case final bool freeze) {
        data['frozen'] = freeze ? (data['today'] as Json)['day'] : null;
      }
      if (input.containsKey('pin')) data['pinned'] = input['pin'];
      if (input['holidays'] case final bool on) data['holidays'] = on;
      for (final row in [...(data['themes'] as List).cast<Json>(), ...dates]) {
        if (row['id'] == input['turnOn']) row['off'] = false;
        if (row['id'] == input['turnOff']) row['off'] = true;
      }
    } else {
      return null;
    }
    return data;
  }

  Json? _jobs(String path) {
    final data = _page('admin/jobs');
    final jobs = (data['jobs'] as List).cast<Json>();
    if (path == 'admin/jobs/backup') {
      upkeep.backUp();
      jobs.insert(0, {
        'id': 'backup-${++_number}',
        'kind': 'backup',
        'title': 'Sample backup',
        'finishedAt': _now,
        'state': 'done',
      });
    } else {
      final parts = path.split('/');
      if (parts.length != 4) return null;
      final row = jobs.where((j) => j['id'] == parts[2]).firstOrNull;
      if (row == null ||
          !(row['actions'] as List? ?? []).contains(parts.last)) {
        return null;
      }
      row['state'] = parts.last == 'retry' ? 'done' : 'cancelled';
      row['actions'] = <String>[];
    }
    return data;
  }
}
