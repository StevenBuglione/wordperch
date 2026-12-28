import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/marketplace.dart';
import 'package:wordperch_playground/reader/admin/keys.dart';
import 'package:wordperch_playground/reader/admin/library_books.dart';
import 'package:wordperch_playground/reader/admin/runtime.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/market/item_page.dart';
import 'package:wordperch_playground/reader/market/release_review.dart';
import 'package:wordperch_playground/studio/owner.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

const _spanish = ReaderStrings('es');

Api _api([Map<String, Object?> replies = const {}]) {
  final owner = SampleOwner();
  return Api(
    Uri.parse('https://example.test/'),
    client: MockClient((request) async {
      final path = request.url.path.split('/api/v2/').last;
      final reply = replies.containsKey(path)
          ? replies[path]
          : owner.reply(
              request.method,
              path,
              request.body.isEmpty ? null : jsonDecode(request.body),
            );
      return http.Response.bytes(utf8.encode(jsonEncode(reply ?? {})), 200);
    }),
  );
}

Future<void> _show(
  WidgetTester tester,
  Widget Function(Api api) page, {
  Map<String, Object?> replies = const {},
  String language = 'en',
  bool phone = true,
}) async {
  final api = _api(replies);
  addTearDown(api.close);
  tester.view
    ..physicalSize = Size(phone ? 402 : 1280, 2400)
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    DisplayScope(
      false,
      phoneScreen: phone,
      child: MaterialApp(
        locale: Locale(language),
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
}

Json _book(String title, {bool? corrected}) => {
  'id': title,
  'path': '$title.epub',
  'digest': 'synthetic',
  'addedAt': 1,
  'changedAt': 1,
  'corrected': ?corrected,
  'metadata': {
    'title': title,
    'authors': ['Mara Quill'],
    'words': 24000,
    'series': null,
    'isbn': null,
    'publisher': null,
    'language': 'en',
    'cover': null,
  },
};

void main() {
  testWidgets('only a corrected book offers its file’s own details', (
    tester,
  ) async {
    Future<int> offered(bool? corrected) async {
      await tester.pumpWidget(const SizedBox());
      await _show(
        tester,
        (api) => LibraryBooks(api, 'shelf'),
        replies: {
          'admin/libraries/shelf/entries': [
            _book('The Lantern', corrected: corrected),
          ],
        },
      );
      expect(find.text('The Lantern'), findsOneWidget);
      return find.byTooltip('Use the file’s own details').evaluate().length;
    }

    expect(await offered(false), 0);
    expect(await offered(true), 1);
    expect(await offered(null), 1, reason: 'an older server does not say');
  });

  testWidgets('nothing but the usual space follows an installed plugin’s '
      'source', (tester) async {
    final source = _api();
    addTearDown(source.close);
    final market = await PluginShop(source).browse();
    final offered = market.items.firstWhere(
      (one) => one.id == 'wordperch-stump',
    );
    final item = MarketplaceItem.fromJson({
      ...offered.toJson(),
      'state': MarketplaceState.installed.wire,
    });
    await _show(
      tester,
      (api) => PluginItemPage(PluginShop(api), item),
      replies: {
        'admin/marketplace': {
          ...market.toJson(),
          'items': [item.toJson()],
        },
      },
    );
    final origin = tester.getRect(find.byType(ReleaseOrigin));
    final column = tester.widget<Column>(
      find
          .ancestor(
            of: find.byType(ReleaseOrigin),
            matching: find.byType(Column),
          )
          .first,
    );
    final at = column.children.indexWhere((one) => one is ReleaseOrigin);
    expect(origin.height, greaterThan(0));
    expect(column.children[at + 1], isNot(isA<SizedBox>()));
  });

  testWidgets('what AI programs did is said in the reader’s language', (
    tester,
  ) async {
    final at = DateTime(2026, 3, 9, 20, 5).millisecondsSinceEpoch ~/ 1000;
    await _show(
      tester,
      language: 'es',
      (api) =>
          Scaffold(body: SingleChildScrollView(child: ContainerStatus(api))),
      replies: {
        'admin/agent-runtime': {
          'engine': null,
          'harnesses': [
            {
              'id': 'claude',
              'label': 'Claude Code',
              'state': 'ready',
              'runs': [
                {
                  'kind': 'sign_in',
                  'startedAt': at,
                  'seconds': 12,
                  'outcome': 'completed',
                  'reason': null,
                },
                {
                  'kind': 'credentials',
                  'startedAt': at - 60,
                  'seconds': null,
                  'outcome': 'discarded',
                  'reason': null,
                },
              ],
            },
          ],
          'egress': [
            {
              'provider': 'claude',
              'label': 'Claude Code',
              'state': 'restarting',
              'hosts': ['api.example.test'],
              'openWeb': false,
              'since': null,
              'restarts': 1,
              'problem': null,
              'admitted': 4,
              'refused': 1,
              'refusals': [
                {
                  'at': '2026-03-09T20:05:00Z',
                  'method': 'CONNECT',
                  'host': 'elsewhere.test',
                  'port': '443',
                  'reason': 'not-allowed',
                },
              ],
            },
          ],
        },
      },
    );
    await tester.tap(find.text(_spanish.adminProgramActivity));
    await tester.pumpAndSettle();
    final said = tester
        .widgetList<Text>(find.byType(Text))
        .map((one) => one.data ?? '')
        .join('\n');
    expect(said, contains('Claude Code · ${_spanish.adminRunSignIn}'));
    expect(said, contains('${_spanish.adminRunCompleted} · 12 s'));
    expect(said, contains(_spanish.adminRunDiscarded));
    expect(said, contains('Claude Code · ${_spanish.adminProxyRestarting}'));
    expect(said, contains(_spanish.adminFilterNotListed));
    for (final code in [
      'sign_in',
      'completed',
      'discarded',
      'restarting',
      'not-allowed',
      '2026-03-09T',
    ]) {
      expect(said, isNot(contains(code)));
    }
  });

  for (final phone in [true, false]) {
    testWidgets('when a new key ends lines up with the rest of its form, '
        '${phone ? 'phone' : 'wide'}', (tester) async {
      await _show(
        tester,
        phone: phone,
        (api) => Scaffold(body: SingleChildScrollView(child: OwnerKeys(api))),
      );
      double left(String text) => tester.getTopLeft(find.text(text)).dx;
      expect(left('Expires'), left('New administrator key'));
    });
  }
}
