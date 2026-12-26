import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/marketplace.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/market/item_page.dart';
import 'package:wordperch_playground/reader/market/progress.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

const words = ReaderStrings('en');
const reason = 'The download stopped. Check the server’s connection.';
const names = ['PLUGIN', 'DOWNLOAD', 'PREPARE', 'CHECK', 'SIGN_IN'];

Json steps(List<String> states, {int? received, int? total}) => {
  'steps': [
    for (final (i, state) in states.indexed) {'step': names[i], 'state': state},
  ],
  'received': ?received,
  'total': ?total,
};

final downloading = steps(
  ['DONE', 'NOW', 'WAITING', 'WAITING', 'WAITING'],
  received: 96000000,
  total: 143000000,
);
final stopped = steps(['DONE', 'STOPPED', 'WAITING', 'WAITING', 'WAITING']);

class Shop {
  Shop(this.state, {this.progress, this.problem});
  String state;
  Json? progress;
  String? problem;
  final asked = <String>[];

  Json get item => {
    'id': 'wordperch-codex',
    'name': 'ChatGPT',
    'icon': 'codex',
    'category': 'AI',
    'summary': 'One line',
    'maker': 'WordPerch',
    'version': '1.2.0',
    'size': 61000,
    'gets': <String>[],
    'know': <String>[],
    'sees': <String>[],
    'permissions': <String>[],
    'asks': <String>[],
    'reviewed': true,
    'state': state,
    'progress': ?progress,
    'problem': ?problem,
    'program': {
      'id': 'codex',
      'name': 'ChatGPT',
      'vendor': 'OpenAI',
      'provider': 'codex',
      'terms': 'https://example.test/terms',
      'accepted': false,
      'version': '0.180.0',
    },
  };

  void _change(String action) {
    final installs = action == 'get';
    problem = null;
    state = installs ? 'INSTALLING' : 'GET';
    progress = installs ? downloading : null;
  }

  late final api = Api(
    Uri.parse('https://example.test/books/'),
    client: MockClient((request) async {
      final path = request.url.path.split('/api/v2/').last;
      if (request.method == 'POST') {
        asked.add(path);
        _change(path.split('/').last);
      }
      final answer = path == 'admin/marketplace'
          ? {
              'items': [item],
              'unread': <Json>[],
            }
          : item;
      final status = path.endsWith('/get') ? 202 : 200;
      return http.Response.bytes(utf8.encode(jsonEncode(answer)), status);
    }),
  );
}

Future<void> open(WidgetTester t, Shop shop) async {
  addTearDown(shop.api.close);
  t.view
    ..physicalSize = const Size(402, 1600)
    ..devicePixelRatio = 1;
  addTearDown(t.view.reset);
  await t.pumpWidget(
    DisplayScope(
      false,
      phoneScreen: true,
      child: MaterialApp(
        supportedLocales: readerLocales,
        localizationsDelegates: const [
          ReaderStringsDelegate(),
          ...GlobalMaterialLocalizations.delegates,
        ],
        home: PluginItemPage(
          PluginShop(shop.api),
          MarketplaceItem.fromJson(shop.item),
        ),
      ),
    ),
  );
  await t.pump();
  await t.pump();
}

void main() {
  testWidgets('an install shows every step, how far it is and Cancel', (
    t,
  ) async {
    final handle = t.ensureSemantics();
    final shop = Shop('INSTALLING', progress: downloading);
    await open(t, shop);
    expect(find.text(words.marketDownloadingOf('96', '143')), findsOneWidget);
    for (final (i, (name, state)) in [
      (words.marketStepPlugin, words.marketStepDone),
      (words.marketStepDownload, words.marketStepNow),
      (words.marketStepPrepare, words.marketStepWaiting),
      (words.marketStepCheck, words.marketStepWaiting),
      (words.marketStepSignIn, words.marketStepWaiting),
    ].indexed) {
      expect(find.bySemanticsLabel('${i + 1}. $name, $state'), findsOneWidget);
    }
    final bar = t.widget<LinearProgressIndicator>(
      find.byType(LinearProgressIndicator),
    );
    expect(bar.value, closeTo(.67, .01));
    expect(find.text(words.marketInstall), findsNothing);
    expect(find.text(words.marketRetry), findsNothing);

    await t.tap(find.text(words.commonCancel));
    await t.pumpAndSettle();
    expect(shop.asked, ['admin/marketplace/wordperch-codex/cancel']);
    expect(find.byType(InstallProgress), findsNothing);
    expect(find.text(words.commonCancel), findsNothing);
    expect(find.text(words.marketInstall), findsOneWidget);
    handle.dispose();
  });

  testWidgets('a stopped install says why and starts again from its button', (
    t,
  ) async {
    final handle = t.ensureSemantics();
    final shop = Shop('STOPPED', progress: stopped, problem: reason);
    await open(t, shop);
    expect(find.text(words.marketInstallStopped), findsOneWidget);
    expect(find.text(reason), findsOneWidget);
    expect(
      find.bySemanticsLabel(
        '2. ${words.marketStepDownload}, ${words.marketStopped}',
      ),
      findsOneWidget,
    );
    expect(find.byType(LinearProgressIndicator), findsNothing);
    expect(find.text(words.commonCancel), findsNothing);

    await t.tap(find.text(words.marketRetry));
    await t.pump();
    await t.pump();
    expect(shop.asked, ['admin/marketplace/wordperch-codex/get']);
    expect(find.text(reason), findsNothing);
    expect(find.text(words.marketDownloadingOf('96', '143')), findsOneWidget);
    expect(find.text(words.commonCancel), findsOneWidget);
    await t.pumpWidget(const SizedBox());
    handle.dispose();
  });
}
