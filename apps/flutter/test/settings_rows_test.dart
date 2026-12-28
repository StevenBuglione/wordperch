import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reader_grants.dart';
import 'package:wordperch_playground/reader/admin/permissions.dart';
import 'package:wordperch_playground/reader/admin/plugin_registry.dart';
import 'package:wordperch_playground/reader/connections/grants.dart';
import 'package:wordperch_playground/reader/couch/rows.dart';
import 'package:wordperch_playground/reader/couch/settings.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/navigation.dart';
import 'package:wordperch_playground/reader/settings/phone_switch.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

import 'support/couch.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';

const _screens = {'phone': Size(402, 874), 'tablet': Size(834, 1194)};

double _left(WidgetTester tester, String words) =>
    tester.getTopLeft(find.text(words).last).dx;

Future<void> _open(
  WidgetTester tester,
  String name,
  Size screen,
  Future<void> Function() look,
) {
  final page = phonePages.firstWhere((one) => one.name == name);
  return PhoneTour.run(
    tester,
    (tour) async {
      await page.open(tour);
      await tour.settle();
      await look();
    },
    screen: screen,
    state: page.state,
    path: page.path,
    layout: page.layout,
    replies: page.replies,
  );
}

Future<List<(String, Object?)>> _show(
  WidgetTester tester,
  Widget Function(Api api) page,
  Object? Function(String path) reply,
) async {
  final sent = <(String, Object?)>[];
  final api = Api(
    Uri.parse('https://example.test/'),
    client: MockClient((request) async {
      final path = request.url.path.split('/api/v2/').last;
      if (request.method != 'GET') {
        sent.add((
          path,
          request.body.isEmpty ? null : jsonDecode(request.body),
        ));
      }
      return http.Response.bytes(utf8.encode(jsonEncode(reply(path))), 200);
    }),
  );
  addTearDown(api.close);
  tester.view
    ..physicalSize = const Size(402, 2000)
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    DisplayScope(
      false,
      phoneScreen: true,
      child: MaterialApp(
        locale: const Locale('en'),
        supportedLocales: readerLocales,
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: page(api),
      ),
    ),
  );
  await tester.pumpAndSettle();
  return sent;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final MapEntry(key: device, value: screen) in _screens.entries) {
    for (final name in ['Your scripts', 'AI apps', 'Automations']) {
      testWidgets('$name has the switches of every other page, $device', (
        tester,
      ) async {
        await _open(tester, name, screen, () async {
          expect(find.byType(PhoneSwitch), findsWidgets);
          expect(find.byType(SwitchListTile), findsNothing);
          expect(find.byType(ChoiceChip), findsNothing);
        });
      });
    }

    testWidgets('the line under the address starts where the address does, '
        '$device', (tester) async {
      await _open(tester, 'Your scripts', screen, () async {
        expect(
          _left(
            tester,
            'Send requests here with the key made below as a Bearer token.',
          ),
          moreOrLessEquals(_left(tester, 'API address'), epsilon: 1),
        );
      });
    });

    testWidgets('what a person may do lines up with its headings, $device', (
      tester,
    ) async {
      await _open(tester, 'A person’s permissions', screen, () async {
        final edge = _left(tester, 'Allowed');
        for (final row in ['All their libraries', 'Upload files', 'Each day']) {
          expect(
            _left(tester, row),
            moreOrLessEquals(edge, epsilon: 1),
            reason: row,
          );
        }
      });
    });

    testWidgets('adding a group lines up with the groups, $device', (
      tester,
    ) async {
      await _open(tester, 'Company sign-in', screen, () async {
        expect(
          _left(tester, 'Add group'),
          moreOrLessEquals(_left(tester, 'Family'), epsilon: 1),
        );
      });
    });
  }

  testWidgets('a plugin that is off is said once for all its libraries', (
    tester,
  ) async {
    await _open(
      tester,
      'Libraries with their plugin off',
      const Size(834, 1194),
      () async => expect(find.text('Kavita is turned off'), findsOneWidget),
    );
  });

  testWidgets('a plugin whose size is unknown does not claim 0 MB', (
    tester,
  ) async {
    await _open(tester, 'A missing plugin', _screens['phone']!, () async {
      expect(find.text('Install'), findsOneWidget);
      expect(find.textContaining('MB'), findsNothing);
    });
  });

  testWidgets('a plugin that asks for nothing says so in line with the rest', (
    tester,
  ) async {
    await _show(
      tester,
      (_) => Scaffold(
        body: Builder(
          builder: (context) => Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [const Text('Minimal'), permissions(context, const {})],
          ),
        ),
      ),
      (_) => {},
    );
    expect(
      tester.getTopLeft(find.text('No permissions requested.')).dx,
      tester.getTopLeft(find.text('Minimal')).dx,
    );
  });

  testWidgets('one library can be taken from a person', (tester) async {
    final sent = await _show(
      tester,
      (api) => Scaffold(
        body: SingleChildScrollView(
          child: ReaderPermissions(api, 'user', 'A reader'),
        ),
      ),
      (_) => {
        'permissions': {'libraries': null},
        'libraries': [
          {'id': 'a', 'name': 'Attic'},
          {'id': 'b', 'name': 'Cellar'},
        ],
      },
    );
    expect(find.text('Attic'), findsNothing);
    await tester.tap(find.text('All their libraries'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Attic'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Save permissions'));
    await tester.pumpAndSettle();
    expect(sent.single.$1, 'admin/readers/user/permissions');
    expect((sent.single.$2! as Map)['libraries'], ['b']);
  });

  testWidgets('a new key is shown once, can be copied and ends when chosen', (
    tester,
  ) async {
    String? copied;
    final messenger = tester.binding.defaultBinaryMessenger
      ..setMockMethodCallHandler(SystemChannels.platform, (call) async {
        if (call.method == 'Clipboard.setData') {
          copied = (call.arguments as Map)['text'] as String;
        }
        return null;
      });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    final sent = await _show(
      tester,
      (api) => GrantPage(api, ReaderGrant.script, agents: false),
      (_) => {
        'keys': <Object>[],
        'libraries': <Object>[],
        'secret': 'sample-only',
        'key': <String, Object>{},
      },
    );
    await tester.tap(find.text('Expires'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('30 days'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Make key'));
    for (var frame = 0; frame < 10; frame++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect((sent.single.$2! as Map)['expiresInDays'], 30);
    expect(find.text('sample-only'), findsOneWidget);
    await tester.tap(find.text('Copy key'));
    await tester.pump();
    expect(copied, 'sample-only');
    expect(find.text('sample-only'), findsOneWidget);
    await tester.tap(find.text('Done'));
    await tester.pumpAndSettle(const Duration(seconds: 1));
    expect(find.text('sample-only'), findsNothing);
  });

  testWidgets('the settings of a TV are capsules', (tester) async {
    await Couch.app(tester, (couch) async {
      ReaderNavigation.of(
        tester.element(find.byType(Scaffold).first),
      )!.visit!(const ReaderLocation(['settings'])).ignore();
      await couch.settle();
      final row = find.descendant(
        of: find.byType(CouchSettings),
        matching: find.widgetWithText(CouchRow, 'Text size'),
      );
      final box = find.descendant(
        of: row,
        matching: find.byWidgetPredicate(
          (one) => one is Container && one.decoration is BoxDecoration,
        ),
      );
      final shape = tester.widget<Container>(box).decoration! as BoxDecoration;
      final corner = shape.borderRadius! as BorderRadius;
      expect(
        corner.topLeft.x * 2,
        greaterThanOrEqualTo(tester.getSize(box).height),
      );
    });
  });
}
