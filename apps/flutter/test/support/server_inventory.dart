import 'package:flutter/semantics.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/settings/heading.dart';

import 'phone_tour.dart';

typedef ActionOutcome = ({List<String> calls, String opens});

class PageInventory {
  PageInventory(this.facts, this.actions);

  factory PageInventory.fromJson(Json json) => PageInventory(
    {...(json['facts'] as List).cast<String>()},
    {
      for (final MapEntry(:key, :value) in (json['actions'] as Json).entries)
        key: (
          calls: ((value as Json)['calls'] as List).cast<String>(),
          opens: value['opens'] as String,
        ),
    },
  );

  final Set<String> facts;
  final Map<String, ActionOutcome> actions;

  Json toJson() => {
    'facts': facts.toList()..sort(),
    'actions': {
      for (final name in actions.keys.toList()..sort())
        name: {'calls': actions[name]!.calls, 'opens': actions[name]!.opens},
    },
  };
}

class ServerScenario {
  const ServerScenario(
    this.name,
    this.replies, {
    this.path = const ['admin'],
    this.state = 'owner',
    this.inside = const [],
    this.store = false,
  });
  final String name, state;
  final Map<String, Object> replies;
  final List<String> path, inside;
  final bool store;

  ServerScenario within(List<String> pages) => ServerScenario(
    name,
    replies,
    path: path,
    state: state,
    inside: pages,
    store: store,
  );

  Future<void> _visit(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour, List<String> calls) body,
  ) async {
    final calls = <String>[];
    await PhoneTour.run(
      tester,
      (tour) => body(tour, calls),
      screen: const Size(402, 3200),
      state: state,
      path: path,
      store: store,
      replies: {
        ...replies,
        '*': (http.BaseRequest request) {
          if (request.method != 'GET') {
            calls.add('${request.method} ${request.url.path}');
          }
          return null;
        },
      },
    );
  }

  Future<PageInventory> read(WidgetTester tester, {Set<String>? only}) async {
    final facts = <String>{};
    final found = <(String?, String)>[];
    for (final page in [null, ...inside]) {
      await _visit(tester, (tour, _) async {
        await _go(tour, page);
        facts.addAll(
          tour.labels
              .expand((label) => label.split('\n'))
              .map(_plain)
              .where((line) => line.isNotEmpty),
        );
        found.addAll([for (final name in tappables(tester).keys) (page, name)]);
      });
    }
    final actions = <String, ActionOutcome>{};
    for (final (page, name) in found) {
      if (only?.contains(name) == false || actions.containsKey(name)) continue;
      await _visit(tester, (tour, calls) async {
        await _go(tour, page);
        calls.clear();
        final node = tappables(tester)[name];
        if (node == null) return;
        tester.semantics.performAction(
          find.semantics.byPredicate((n) => n.id == node.id),
          SemanticsAction.tap,
        );
        await tour.settle();
        actions[name] = (calls: [...calls], opens: _plain(_title(tour)));
      });
    }
    return PageInventory(facts, actions);
  }

  static const deeper = ' › ';

  static Future<void> _go(PhoneTour tour, String? page) async {
    for (final step in page?.split(deeper) ?? const <String>[]) {
      await tour.tap(step);
    }
  }

  static final _moment = RegExp(
    r'(?:Today|Yesterday|[A-Z][a-z]{2} \d{1,2}(?:, \d{4})?), '
    r'\d{1,2}:\d{2}\s[AP]M',
  );

  static String _plain(String label) =>
      label.trim().replaceAll(_moment, 'a date and time');

  static String _title(PhoneTour tour) {
    for (final element in find.byType(SettingsHeading).evaluate()) {
      final title = (element.widget as SettingsHeading).title;
      if (title.isEmpty) continue;
      if (ModalRoute.of(element)?.isCurrent ?? false) return title;
    }
    for (final element in find.byType(Semantics).evaluate()) {
      final said = (element.widget as Semantics).properties;
      if (!(ModalRoute.of(element)?.isCurrent ?? false)) continue;
      if (said.header != true) continue;
      final words = find.descendant(
        of: find.byElementPredicate((e) => e == element),
        matching: find.byType(Text),
      );
      if (words.evaluate().isEmpty) continue;
      return (words.evaluate().first.widget as Text).data ?? '';
    }
    for (final element in find.byType(Text).evaluate()) {
      if (!(ModalRoute.of(element)?.isCurrent ?? false)) continue;
      if ((element.widget as Text).data case final words?) return words;
    }
    return '';
  }
}

Map<String, SemanticsNode> tappables(WidgetTester tester) {
  final found = <String, SemanticsNode>{};
  void look(SemanticsNode node) {
    final data = node.getSemanticsData();
    if (data.hasAction(SemanticsAction.tap)) {
      final name = '${data.label}\n${data.tooltip}'.trim().split('\n').first;
      final plain = ServerScenario._plain(name);
      if (plain.isNotEmpty) found.putIfAbsent(plain, () => node);
    }
    node.visitChildren((child) {
      look(child);
      return true;
    });
  }

  look(
    tester.binding.renderViews.first.owner!.semanticsOwner!.rootSemanticsNode!,
  );
  return found;
}

const _since = 1767214800;

Json _alert(String kind, String action, [String name = '']) => {
  'id': kind,
  'kind': kind,
  'since': _since,
  'name': name,
  'action': action,
};

final _alerts = {
  'backup_failed': _alert('backup_failed', 'back_up'),
  'backup_missing': _alert('backup_missing', 'open_backups'),
  'copy_failed': _alert('copy_failed', 'open_backups'),
  'copy_gone': _alert('copy_gone', 'open_backups'),
  'disk_full': _alert('disk_full', 'open_backups', '93%'),
  'library_silent': _alert('library_silent', 'open_libraries', 'Kavita'),
  'approval_waiting': _alert('approval_waiting', 'open_plugins', 'Maps'),
  'server_update': _alert('server_update', 'open_update', '0.2.0'),
};

Json _steps({
  String library = 'done',
  String invite = 'done',
  bool finished = true,
}) => {
  'finished': finished,
  'dismissed': false,
  'ai': 'done',
  'steps': [
    {'id': 'owner', 'state': 'done'},
    {'id': 'library', 'state': library},
    {'id': 'invite', 'state': invite},
  ],
};

Json _care([List<Json> now = const [], List<Json> aside = const []]) => {
  'alerts': now,
  'setAside': aside,
};

const _update = {
  'current': '0.1.0',
  'latest': '0.2.0',
  'newer': true,
  'notes': 'https://example.test/notes',
  'checkedAt': _since,
  'checks': true,
  'install': 'container',
};

Map<String, Object> _server({
  Json? care,
  Json? setup,
  Json? update,
  Map<String, Object> more = const {},
}) => {
  'GET admin/alerts': care ?? _care(),
  'GET admin/setup': setup ?? _steps(),
  'GET admin/server-update':
      update ?? {..._update, 'newer': false, 'latest': '0.1.0'},
  ...more,
};

final calmServer = ServerScenario('all is well', _server());

final serverScenarios = [
  for (final MapEntry(:key, :value) in _alerts.entries)
    ServerScenario(key, _server(care: _care([value]))),
  ServerScenario(
    'several at once, two set aside',
    _server(
      care: _care(
        [
          _alerts['backup_failed']!,
          _alerts['library_silent']!,
          _alerts['server_update']!,
        ],
        [_alerts['disk_full']!, _alerts['approval_waiting']!],
      ),
    ),
    inside: const ['2 things set aside'],
  ),
  ServerScenario(
    'only things set aside',
    _server(care: _care([], [_alerts['server_update']!])),
  ),
  ServerScenario(
    'the check fails',
    _server(more: {'GET admin/alerts': () => http.Response('{}', 500)}),
  ),
  ServerScenario(
    'setup left',
    _server(
      setup: _steps(library: 'todo', invite: 'todo', finished: false),
    ),
  ),
  ServerScenario(
    'no library',
    _server(
      setup: _steps(library: 'todo'),
      more: {
        'GET admin/overview': {'version': '0.1', 'readers': 1, 'books': 0},
      },
    ),
  ),
  ServerScenario(
    'nobody else',
    _server(
      more: {
        'GET admin/overview': {
          'kavitaOrigin': 'https://example.test',
          'version': '0.1',
          'readers': 0,
          'books': 13,
        },
      },
    ),
  ),
  ServerScenario('a new version', _server(update: _update)),
  ServerScenario(
    'updates are not checked',
    _server(
      update: {..._update, 'newer': false, 'checks': false, 'latest': null},
    ),
  ),
  ServerScenario('a phone with Face ID', _server(), state: 'facePhone'),
];

final peopleScenario = ServerScenario(
  'people',
  _server(
    more: {
      'GET admin/readers': {
        'readers': [
          {
            'id': 'owner',
            'name': 'Nora',
            'active': true,
            'signedIn': true,
            'role': 'admin',
            'wordPerchAccount': true,
          },
          {
            'id': 'user',
            'name': 'Theo',
            'active': true,
            'signedIn': false,
            'role': 'reader',
            'oidcLinked': true,
          },
          {
            'id': 'gone',
            'name': 'Imani',
            'active': false,
            'signedIn': false,
            'role': 'reader',
            'wordPerchAccount': true,
          },
        ],
      },
      'GET admin/intelligence/usage': [
        {
          'reader': 'owner',
          'usage': {'month': 12},
        },
      ],
    },
  ),
  path: const ['admin', 'readers'],
);
