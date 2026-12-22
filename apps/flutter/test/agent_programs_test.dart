import 'dart:async';
import 'dart:convert';

import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/admin/agent_program.dart';
import 'package:wordperch_playground/reader/admin/runtime.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

const _terms = 'https://example.com/terms';
const w = ReaderStrings('en');

Json _failed(String reason) => {
  'at': 1766000000,
  'outcome': 'failed',
  'reasons': [reason],
};

class _Server {
  Json claude = {'state': 'not_installed'};
  bool approved = false, engine = true;
  int reads = 0;
  final sent = <(String, String, Json?)>[];
  Completer<void>? hold;
  int answer = 200;

  late final api = Api(
    Uri.parse('https://example.test'),
    client: MockClient((request) async {
      if (request.method != 'GET') {
        final body = request.body.isEmpty
            ? null
            : jsonDecode(request.body) as Json;
        sent.add((request.method, request.url.path, body));
        if (body?['approved'] case final bool now) approved = now;
        await hold?.future;
        return _reply({
          'code': 'recipe_setting_refused',
          'message': 'Read the newest terms first.',
        }, answer);
      }
      reads++;
      return _reply(status);
    }),
  );

  http.Response _reply(Object value, [int code = 200]) => http.Response(
    jsonEncode(value),
    code,
    headers: {'content-type': 'application/json'},
  );

  Json get status => {
    'engine': engine
        ? {
            'kind': 'podman',
            'version': '6.0.2',
            'rootless': true,
            'virtualMachine': false,
          }
        : null,
    'warning': null,
    'unavailable': engine ? null : 'Podman isn’t running',
    'updates': 'daily',
    'harnesses': [
      {'id': 'claude', 'label': 'Claude', 'version': '2.1.337', ...claude},
      {
        'id': 'codex',
        'label': 'ChatGPT plan with Codex',
        'version': '0.177.4',
        'state': engine ? 'not_installed' : 'needs_engine',
      },
      {
        'id': 'opencode',
        'label': 'OpenRouter',
        'version': '2.5.1',
        'state': engine ? 'not_installed' : 'needs_engine',
      },
    ],
    'recipes': {
      'registry': null,
      'programs': [
        for (final (id, name, version) in [
          ('claude', 'Claude', '2.1.337'),
          ('codex', 'Codex', '0.177.4'),
          ('opencode', 'OpenCode', '2.5.1'),
        ])
          {
            'id': id,
            'name': name,
            'version': version,
            'revision': 1,
            'origin': 'bundled',
            'reviewed': true,
            'signedBy': null,
            'vendor': 'Example',
            'terms': _terms,
            'approved': id == 'claude' && approved,
            'approvedAt': null,
            'sources': ['https://example.com/$id'],
            'unavailable': null,
            'checkedAt': null,
            'problem': null,
          },
      ],
    },
  };

  void downloading(int received, int? total) => claude = {
    'state': 'not_installed',
    'installing': {
      'phase': 'downloading',
      'received': received,
      'total': ?total,
    },
  };
}

Widget _app(Api api, {bool still = false}) => MaterialApp(
  locale: const Locale('en'),
  supportedLocales: const [Locale('en'), Locale('es')],
  localizationsDelegates: const [
    ReaderStringsDelegate(),
    ...GlobalMaterialLocalizations.delegates,
  ],
  home: MediaQuery(
    data: MediaQueryData(size: const Size(402, 874), disableAnimations: still),
    child: Scaffold(body: SingleChildScrollView(child: ContainerStatus(api))),
  ),
);

Finder _claude(String label) => find.descendant(
  of: find.byKey(const ValueKey('claude')),
  matching: find.textContaining(label, findRichText: true),
);

double? _bar(WidgetTester t) => t
    .widget<LinearProgressIndicator>(
      find.descendant(
        of: find.byKey(const ValueKey('claude')),
        matching: find.byType(LinearProgressIndicator),
      ),
    )
    .value;

Future<void> _show(WidgetTester t, _Server s, {bool still = true}) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = const Size(402, 874);
  addTearDown(t.view.reset);
  await t.pumpWidget(_app(s.api, still: still));
  await t.pump();
  await t.pump();
}

Future<void> _poll(WidgetTester t) async {
  await t.pump(const Duration(seconds: 1));
  await t.pump();
  await t.pump();
}

void main() {
  testWidgets('every program says whether it is installed', (t) async {
    final s = _Server()
      ..approved = true
      ..claude = {'state': 'ready', 'installed': '2.1.337'};
    await _show(t, s);
    expect(find.text('ChatGPT Codex'), findsOneWidget);
    expect(find.text('OpenCode'), findsOneWidget);
    expect(_claude(w.adminProgramInstalled), findsOneWidget);
    expect(_claude('2.1.337'), findsOneWidget);
    expect(find.text(w.adminProgramInstall), findsNWidgets(2));
    final button = find.bySemanticsLabel(
      '${w.adminProgramInstall}, ChatGPT Codex',
    );
    expect(t.getSemantics(button).rect.width, lessThan(200));
    expect(find.text(w.adminProgramTurnOff), findsNothing);
    await t.tap(find.text('Claude'));
    await t.pumpAndSettle();
    expect(find.text(w.adminProgramTurnOff), findsOneWidget);
  });

  testWidgets('installing starts after the terms and shows at once', (t) async {
    final s = _Server();
    await _show(t, s);
    final install = find.descendant(
      of: find.byKey(const ValueKey('claude')),
      matching: find.text(w.adminProgramInstall),
    );
    await t.tap(install);
    await t.pumpAndSettle();
    expect(find.textContaining(_terms), findsOneWidget);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(s.sent, isEmpty);

    await t.tap(install);
    await t.pumpAndSettle();
    s.hold = Completer();
    await t.ensureVisible(find.text(w.adminAgentAllowConfirm));
    await t.tap(find.text(w.adminAgentAllowConfirm));
    await t.pumpAndSettle();
    expect(s.sent.single.$2, endsWith('/agent-runtime/claude/downloads'));
    expect(s.sent.single.$3, {'approved': true, 'terms': _terms});
    expect(_claude(w.adminProgramWaiting), findsOneWidget);

    s.downloading(61000000, 142000000);
    s.hold!.complete();
    await t.pump();
    await t.pump();
    await t.pump();
    expect(_claude(w.adminProgramDownloading), findsOneWidget);
    expect(_claude('42% · 61 of 142 MB'), findsOneWidget);
    expect(_claude(w.commonCancel), findsOneWidget);
  });

  testWidgets('progress follows the server every second and never goes back', (
    t,
  ) async {
    final s = _Server()
      ..approved = true
      ..downloading(2000000, null);
    await _show(t, s);
    expect(_claude('2.0 MB'), findsOneWidget);
    s.downloading(100000000, 200000000);
    await _poll(t);
    expect(_bar(t), .5);
    s.downloading(50000000, 200000000);
    await _poll(t);
    expect(_bar(t), .5);
    for (final (phase, label) in [
      ('building', w.adminProgramBuilding),
      ('checking', w.adminProgramChecking),
    ]) {
      s.claude = {
        'state': 'not_installed',
        'installing': {'phase': phase},
      };
      await _poll(t);
      expect(_claude(label), findsOneWidget);
    }
    s.claude = {'state': 'ready', 'installed': '2.1.337'};
    await _poll(t);
    expect(_claude(w.adminProgramInstalled), findsOneWidget);
    final reads = s.reads;
    await t.pump(const Duration(seconds: 10));
    expect(s.reads, reads, reason: 'nothing is installing, so it rests');
    await t.pump(const Duration(seconds: 11));
    expect(s.reads, reads + 1);
  });

  testWidgets('cancelling withdraws the approval and shows at once', (t) async {
    final s = _Server()
      ..approved = true
      ..downloading(61000000, 142000000);
    await _show(t, s);
    s.hold = Completer();
    await t.tap(_claude(w.commonCancel));
    await t.pump();
    expect(_claude(w.adminProgramMissing), findsOneWidget);
    expect(s.sent.single.$3, {'approved': false, 'terms': ''});
    s.claude = {'state': 'not_installed'};
    s.hold!.complete();
    await t.pumpAndSettle();
    expect(_claude(w.adminProgramInstall), findsOneWidget);
  });

  testWidgets('a failure says why and can be tried again', (t) async {
    const reason = 'The download’s server answered 503';
    final s = _Server()
      ..approved = true
      ..claude = {'state': 'not_installed', 'lastCheck': _failed(reason)};
    await _show(t, s);
    expect(_claude(w.adminProgramFailed), findsOneWidget);
    expect(_claude(reason), findsOneWidget);
    await t.tap(_claude(w.commonTryAgain));
    await t.pump();
    expect(s.sent.single.$2, endsWith('/agent-runtime/claude/update'));
    await t.pumpAndSettle();
  });

  testWidgets('without approval an old refusal is not shown as a failure', (
    t,
  ) async {
    final s = _Server()
      ..claude = {'state': 'not_installed', 'lastCheck': _failed('Not yet')};
    await _show(t, s);
    expect(_claude(w.adminProgramMissing), findsOneWidget);
    expect(_claude('Not yet'), findsNothing);
  });

  testWidgets('an update and a missing Podman are named', (t) async {
    final s = _Server()
      ..approved = true
      ..claude = {'state': 'update_available', 'installed': '2.1.300'};
    await _show(t, s);
    expect(_claude(w.adminProgramAvailable), findsOneWidget);
    await t.tap(find.text(w.adminUpdate));
    await t.pump();
    expect(s.sent.single.$2, endsWith('/claude/update'));
    await t.pumpAndSettle();

    final none = _Server()
      ..engine = false
      ..claude = {'state': 'needs_engine'};
    await t.pumpWidget(const SizedBox.shrink());
    await _show(t, none);
    expect(find.text('Podman isn’t running'), findsOneWidget);
    expect(_claude(w.adminProgramNeedsPodman), findsOneWidget);
    expect(find.text(w.adminProgramInstall), findsNothing);
  });

  testWidgets('a refused install returns to its button and says why', (
    t,
  ) async {
    final s = _Server()..answer = 422;
    await _show(t, s);
    await t.tap(_claude(w.adminProgramInstall));
    await t.pumpAndSettle();
    await t.ensureVisible(find.text(w.adminAgentAllowConfirm));
    await t.tap(find.text(w.adminAgentAllowConfirm));
    await t.pump();
    await t.pump(const Duration(milliseconds: 600));
    expect(find.text('Read the newest terms first.'), findsOneWidget);
    await t.pumpAndSettle();
  });

  testWidgets('a screen reader hears each change of state, not each percent', (
    t,
  ) async {
    final handle = t.ensureSemantics();
    final s = _Server()
      ..approved = true
      ..downloading(20000000, 200000000);
    await _show(t, s);
    final row = find.bySemanticsLabel(RegExp('^Claude, For .*Downloading'));
    SemanticsData heard() => t.getSemantics(row).getSemanticsData();
    expect(heard().flagsCollection.isLiveRegion, isTrue);
    final before = heard().label;
    s.downloading(60000000, 200000000);
    await _poll(t);
    expect(heard().label, before);
    s.claude = {'state': 'ready', 'installed': '2.1.337'};
    await _poll(t);
    final done = find.bySemanticsLabel(RegExp('^Claude, For .*Installed'));
    expect(
      t.getSemantics(done).getSemanticsData().flagsCollection.isLiveRegion,
      isTrue,
    );
    handle.dispose();
  });

  test('a program from a plugin and an unknown phase are understood', () {
    final programs = agentPrograms({
      'engine': {'kind': 'podman'},
      'harnesses': [
        {
          'id': 'hello',
          'label': 'Hello',
          'state': 'not_installed',
          'installing': {'phase': 'new'},
        },
      ],
      'recipes': {'registry': null, 'programs': <Json>[]},
    });
    expect(programs.single.name, 'Hello');
    expect(programs.single.stage, ProgramStage.waiting);
  });
}
