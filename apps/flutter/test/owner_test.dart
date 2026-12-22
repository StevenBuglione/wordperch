import 'dart:convert';

import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoAlertDialog, CupertinoDialogAction;
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/admin/common.dart';
import 'package:wordperch_playground/reader/admin/home.dart';
import 'package:wordperch_playground/reader/admin/intelligence.dart';
import 'package:wordperch_playground/reader/admin/permissions.dart';
import 'package:wordperch_playground/reader/admin/plugins.dart';
import 'package:wordperch_playground/reader/admin/readers.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/owner_page.dart';
import 'package:wordperch_playground/studio/owner.dart';

import 'display_window.dart';

class _Server {
  final requests = <http.Request>[];
  final owner = SampleOwner();
  bool denied;
  _Server({this.denied = false});
  late final api = Api(
    Uri.parse('https://example.test/private'),
    client: MockClient((r) async {
      requests.add(r);
      if (denied) return http.Response('{}', 403);
      final name = r.url.path.split('/api/v2/').last;
      final Object data = switch (name) {
        'capabilities' => {
          'apiMajor': 2,
          'displayMajor': 2,
          'libraryConfigured': true,
        },
        'auth/methods' => {'kavita': true},
        'books' => {
          'books': [
            {'title': 'Sample', 'id': 'item', 'library': 'Books'},
          ],
          'libraries': ['Books'],
        },
        _ =>
          owner.reply(
                r.method,
                name,
                r.body.isEmpty ? null : jsonDecode(r.body),
              ) ??
              {},
      };
      return http.Response.bytes(utf8.encode(jsonEncode(data)), 200);
    }),
  );
  Iterable<http.Request> get writes => requests.where((r) => r.method != 'GET');
}

void main() {
  test(
    'invitation links use the installation prefix and accept both link forms',
    () {
      final s = _Server();
      final uri = Uri.parse(invitationUrl(s.api, 'abc + &'));
      expect(uri.path, '/private/reader/');
      expect(invitationFrom(uri), 'abc + &');
      expect(
        invitationFrom(Uri.parse('https://example.test/reader/#/?invite=abcd')),
        'abcd',
      );
      expect(
        invitationFrom(Uri.parse('https://example.test/reader/?invite=')),
        isNull,
      );
    },
  );
  test('owner calendar, price and limit rules', () {
    expect(homeWords(' S, s, A, B, C, D,E,F,G,H'), [
      'S',
      'A',
      'B',
      'C',
      'D',
      'E',
      'F',
      'G',
    ]);
    expect(validLimits({'dailyRequests': 20, 'monthlyRequests': 10}), isFalse);
    expect(validLimits({'monthlyRequests': 100}), isTrue);
    expect(price({'amount': 20, 'currency': 'USD'}), '<0.0001 USD');
  });
  testWidgets('owner controls stay off native clients and denied sessions', (
    t,
  ) async {
    for (final browser in [false, true]) {
      final s = _Server(denied: true);
      await t.pumpWidget(
        MaterialApp(
          home: OwnerPage(Access(s.api, browser: browser), key: UniqueKey()),
        ),
      );
      await t.pumpAndSettle();
      expect(find.text('Libraries'), findsNothing);
      expect(s.requests.length, browser ? 1 : 0);
    }
  });
  testWidgets('A phone cancels removal and rechecks access on return', (
    t,
  ) async {
    final s = _Server();
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(402, 874);
    addTearDown(t.view.reset);
    await t.pumpWidget(
      MaterialApp(home: OwnerPage(Access(s.api, browser: true))),
    );
    await t.pumpAndSettle();
    await t.tap(find.text('Libraries'));
    await t.pumpAndSettle();
    await t.tap(find.byIcon(Icons.more_horiz).first);
    await t.pumpAndSettle();
    await t.tap(find.text('Remove'));
    await t.pumpAndSettle();
    expect(find.byType(CupertinoAlertDialog), findsOneWidget);
    final remove = find.widgetWithText(CupertinoDialogAction, 'Remove');
    expect(t.widget<CupertinoDialogAction>(remove).isDestructiveAction, isTrue);
    await t.tap(find.text('Cancel'));
    await t.pumpAndSettle();
    expect(find.byType(CupertinoAlertDialog), findsNothing);
    s.denied = true;
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(find.text('Libraries'), findsNothing);
    expect(find.text('System health'), findsNothing);
    expect(s.writes, isEmpty);
  });

  testWidgets('A small phone can cancel an invitation above the keyboard', (
    t,
  ) async {
    final s = _Server();
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(360, 800);
    addTearDown(t.view.reset);
    await t.pumpWidget(
      MaterialApp(
        home: OwnerPage(Access(s.api, browser: true), initial: 'readers'),
      ),
    );
    await t.pumpAndSettle();
    await t.tap(find.text('Invite reader'));
    await t.pumpAndSettle();
    expect(find.byType(BottomSheet), findsOneWidget);
    final action = find.widgetWithText(FilledButton, 'Create invitation');
    expect(t.widget<FilledButton>(action).onPressed, isNull);
    t.view.viewInsets = const FakeViewPadding(bottom: 360);
    await t.enterText(find.byType(TextFormField), 'Sample');
    await t.pumpAndSettle();
    expect(t.widget<FilledButton>(action).onPressed, isNotNull);
    expect(t.getBottomRight(action).dy, lessThanOrEqualTo(440));
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(find.byType(BottomSheet), findsNothing);
    expect(s.writes, isEmpty);
  });

  for (final d in Display.values) {
    testWidgets('browser owner pages at ${d.name} width never write on entry', (
      t,
    ) async {
      final pages = d.readerChrome || d.couch;
      final s = _Server();
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(
        presetWindow(
          d,
          MaterialApp(home: OwnerPage(Access(s.api, browser: true))),
          tv: false,
        ),
      );
      await t.pumpAndSettle();
      expect(find.text('System health'), findsOneWidget);
      for (final name in [
        'Libraries',
        'Readers and devices',
        'Sign-in',
        'Home',
        'AI and X-Ray',
        'Plugins',
        'Jobs',
        'API keys',
        'Feedback',
        'Settings',
      ]) {
        if (!pages && d.w < 850) {
          await t.tap(find.byTooltip('Admin pages'));
          await t.pumpAndSettle();
        }
        final tab = find
            .text(pages && name == 'Settings' ? 'Server settings' : name)
            .first;
        await t.ensureVisible(tab);
        await t.pumpAndSettle();
        await t.tap(tab);
        await t.pumpAndSettle();
        expect(t.takeException(), isNull, reason: name);
        if (pages) {
          expect(find.text('System health'), findsNothing);
          if (name == 'Settings' || name == 'API keys') {
            final option = find.text(
              name == 'Settings' ? 'Offline copies' : 'Expires',
            );
            await t.ensureVisible(option);
            await t.pumpAndSettle();
            await t.tap(option);
            await t.pumpAndSettle();
            expect(
              find.text(name == 'Settings' ? '10 GB' : 'No expiry'),
              findsOneWidget,
            );
            await t.binding.handlePopRoute();
            await t.pumpAndSettle();
          }
          await t.binding.handlePopRoute();
          await t.pumpAndSettle();
          expect(find.text('System health'), findsOneWidget);
        }
      }
      expect(s.writes, isEmpty);
      expect(
        s.requests.where(
          (r) =>
              r.url.path.endsWith('reader/local-provider') ||
              r.url.path.endsWith('admin/intelligence') ||
              r.url.path.contains('admin/local-provider'),
        ),
        isEmpty,
      );
      expect(
        s.requests.any((r) => r.url.path.endsWith('admin/settings')),
        isTrue,
      );
      await t.pumpWidget(const SizedBox.shrink());
    });
  }
  testWidgets('Owner routes support a narrow phone at double text size', (
    t,
  ) async {
    final s = _Server();
    final d = Display.small;
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = Size(d.w, d.h);
    t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
    t.platformDispatcher.textScaleFactorTestValue = 2;
    t.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(
          highContrast: true,
          disableAnimations: true,
        );
    addTearDown(t.view.reset);
    addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
    addTearDown(t.platformDispatcher.clearAccessibilityFeaturesTestValue);
    for (final path in [
      'overview',
      'libraries',
      'readers',
      'sign-in',
      'home',
      'ai',
      'plugins',
      'jobs',
      'keys',
      'feedback',
      'settings',
    ]) {
      await t.pumpWidget(
        MaterialApp(
          home: OwnerPage(
            Access(s.api, browser: true),
            key: UniqueKey(),
            initial: path,
          ),
        ),
      );
      await t.pumpAndSettle();
      expect(t.takeException(), isNull, reason: path);
    }
    await t.pumpWidget(const SizedBox.shrink());
    expect(s.writes, isEmpty);
  });
  testWidgets('plugin approval transmits only permissions requested', (
    t,
  ) async {
    final s = _Server();
    await t.pumpWidget(
      MaterialApp(
        home: Scaffold(body: ListView(children: [OwnerPlugins(s.api)])),
      ),
    );
    await t.pumpAndSettle();
    expect(find.textContaining('Read book text'), findsOneWidget);
    expect(s.writes, isEmpty);
    await t.tap(find.text('Allow'));
    await t.pumpAndSettle();
    expect(s.writes.single.url.path, endsWith('/plugins/book/approve'));
    expect(jsonDecode(s.writes.single.body), {
      'permissions': ['text:read'],
    });
  });
  testWidgets(
    'Claude requires a second action and unavailable voice stays disabled',
    (t) async {
      final s = _Server();
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: SingleChildScrollView(child: OwnerIntelligence(s.api)),
          ),
        ),
      );
      await t.pumpAndSettle();
      final claude = find.textContaining(
        'Allow readers to connect their own Claude plan',
      );
      await t.ensureVisible(claude);
      await t.pumpAndSettle();
      await t.tap(claude);
      await t.pumpAndSettle();
      expect(s.writes, isEmpty);
      await t.tap(find.text('Cancel'));
      await t.pumpAndSettle();
      expect(s.writes, isEmpty);
      final voice = find.widgetWithText(
        SwitchListTile,
        'Allow the operator’s ChatGPT voice through Codex',
      );
      expect(t.widget<SwitchListTile>(voice).onChanged, isNull);
    },
  );
  testWidgets('a retired route shows the section error', (t) async {
    var asked = 0;
    final api = Api(
      Uri.parse('https://example.test'),
      client: MockClient((r) async {
        asked++;
        return http.Response('', 404);
      }),
    );
    var built = false;
    await t.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: OwnerSection(api, Operation.adminOverview, (_, _, _) {
            built = true;
            return const SizedBox.shrink();
          }),
        ),
      ),
    );
    await t.pumpAndSettle();
    expect(built, isFalse);
    expect(t.takeException(), isNull);
    expect(
      find.text('This item is no longer in your library.'),
      findsOneWidget,
    );
    await t.tap(find.text('Try again'));
    await t.pumpAndSettle();
    expect(asked, 2);
  });
}
