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
import 'package:wordperch_playground/reader/admin/owner_sign_in.dart';
import 'package:wordperch_playground/reader/admin/permissions.dart';
import 'package:wordperch_playground/reader/admin/plugins.dart';
import 'package:wordperch_playground/reader/admin/readers.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/owner_page.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';
import 'package:wordperch_playground/studio/owner.dart';

import 'display_window.dart';

class _Server {
  final requests = <http.Request>[];
  final owner = SampleOwner();
  bool denied;
  final bool display;
  _Server({this.denied = false, this.display = false});
  int claim = 201;

  late final api = Api(
    Uri.parse('https://example.test/private'),
    isDisplay: display,
    client: MockClient((r) async {
      requests.add(r);
      if (r.url.path.endsWith('/setup/claim')) {
        if (claim == 201) denied = false;
        return http.Response(
          claim == 201 ? '{"state":"owner_ready"}' : '{"code":"refused"}',
          claim,
        );
      }
      if (denied) return http.Response('{"code":"owner_required"}', 403);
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
  testWidgets('owner controls stay off displays and denied sessions', (
    t,
  ) async {
    for (final display in [false, true]) {
      final s = _Server(denied: true, display: display);
      await t.pumpWidget(
        MaterialApp(
          home: OwnerPage(Access(s.api, browser: false), key: UniqueKey()),
        ),
      );
      await t.pumpAndSettle();
      expect(find.text('Libraries'), findsNothing);
      expect(find.byType(OwnerSignIn), display ? findsNothing : findsOneWidget);
      expect(s.requests.length, display ? 0 : 1);
    }
  });
  test('a pasted server code is found inside the command output', () {
    final code = 'aB-_' * 10 + 'xyz';
    expect(serverCode(' $code\n'), code);
    expect(serverCode('Code: $code (15 minutes)'), code);
    expect(serverCode('${code.substring(0, 20)}\n${code.substring(20)}'), code);
    expect(serverCode(code.substring(1)), isNull);
    expect(serverCode('$code$code'), isNull);
  });

  Future<Access> signIn(WidgetTester t, _Server s, {String? initial}) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(402, 874);
    addTearDown(t.view.reset);
    final access = Access(s.api, browser: false);
    await t.pumpWidget(
      MaterialApp(home: OwnerPage(access, reader: true, initial: initial)),
    );
    await t.pumpAndSettle();
    return access;
  }

  Future<void> enter(WidgetTester t, String code) async {
    await t.enterText(find.byType(TextField), code);
    await t.ensureVisible(find.text('Sign in as owner'));
    await t.pumpAndSettle();
    await t.tap(find.text('Sign in as owner'));
    await t.pumpAndSettle();
  }

  testWidgets('a native phone signs the owner in and opens administration', (
    t,
  ) async {
    final s = _Server(denied: true);
    var expelled = 0;
    s.api.onUnauthorized = () => expelled++;
    final access = await signIn(t, s);
    expect(await access.administers, isFalse);
    expect(find.text('./start admin recover'), findsOneWidget);
    await enter(t, 'too short');
    expect(find.textContaining('Copy all 43 characters'), findsOneWidget);
    expect(s.writes, isEmpty);
    for (final (status, message) in [
      (401, 'wrong or has expired'),
      (409, 'isn’t waiting for a code'),
      (429, 'Too many wrong tries'),
    ]) {
      s.claim = status;
      await enter(t, 'a' * 43);
      expect(find.textContaining(message), findsOneWidget);
    }
    expect(expelled, 0);
    s.claim = 201;
    await enter(t, 'a' * 43);
    expect(find.byType(OwnerSignIn), findsNothing);
    expect(find.text('System health'), findsOneWidget);
    expect(await access.administers, isTrue);
    expect(jsonDecode(s.writes.last.body), {
      'code': 'a' * 43,
      'name': 'Owner',
      'remember': true,
    });
  });

  testWidgets('leaving the device unremembered keeps the short session', (
    t,
  ) async {
    final s = _Server(denied: true);
    await signIn(t, s);
    await t.ensureVisible(find.byType(PhoneToggle));
    await t.pumpAndSettle();
    await t.tap(find.byType(PhoneToggle));
    await enter(t, 'a' * 43);
    expect(jsonDecode(s.writes.single.body), {
      'code': 'a' * 43,
      'name': 'Owner',
    });
  });

  testWidgets('a session that ends in use offers the owner sign-in', (t) async {
    final s = _Server();
    final access = await signIn(t, s, initial: 'libraries');
    expect(find.text('Replace Kavita'), findsOneWidget);
    s.denied = true;
    final page = t.state<OwnerSectionState>(find.byType(OwnerSection).first);
    await page.reload();
    await t.pumpAndSettle();
    expect(find.byType(OwnerSignIn), findsOneWidget);
    expect(await access.administers, isFalse);
    await enter(t, 'a' * 43);
    expect(find.text('Replace Kavita'), findsOneWidget);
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
