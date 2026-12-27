import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/marketplace.dart';
import 'package:wordperch_playground/reader/components.dart' show humanError;
import 'package:wordperch_playground/reader/i18n/language.dart';

import 'phone_pages.dart';
import 'phone_tour.dart';

PluginPowers powersOf({required bool store}) => PluginPowers(store: store);
final store = powersOf(store: true);
final direct = powersOf(store: false);
const words = ReaderStrings('en');

final offers = {
  words.marketGet,
  words.marketInstall,
  words.marketUpdate,
  words.marketUpdateAll,
  words.marketUpdates,
  words.marketGoBack,
  words.marketCustom,
  words.marketAddAi,
  words.marketManageAi,
  words.adminDeveloperPlugins,
  words.adminAgentRegistry,
  words.adminBrowse,
  words.clientAllow,
  humanError(const ApiFailure(403, 'not_in_this_app')),
};
final offering = RegExp(
  r'\b(?:install(?!ed\b)\w*|registr(?:y|ies)|marketplace)\b',
  caseSensitive: false,
);
const harmless = {'Only the person who installs it can use it for now.'};
final aboutTheServerItself = {
  'Updates, asking first': {words.updatesConfirm},
  'Updates, going back asks first': {words.updatesBackConfirm},
};
const absentInStores = {
  'Plugin updates',
  'A plugin',
  'The S3 storage plugin',
  'Your own voice service',
  'Plugins from AI programs',
};

Map<String, Object> runtime({bool own = false}) => {
  'engine': {'kind': 'podman', 'version': '5.4', 'rootless': true},
  'harnesses': [
    {
      'id': 'claude',
      'label': 'Claude Code',
      'version': '2.1.9',
      'installed': '2.1.4',
      'state': 'outdated',
    },
    {'id': 'codex', 'label': 'ChatGPT', 'version': '2.1.9', 'state': 'missing'},
  ],
  'recipes': {
    'registry': own
        ? {
            'address': 'example.test/recipes',
            'keyIds': ['0a1b'],
          }
        : null,
    'programs': [
      {
        'id': 'claude',
        'name': 'Claude Code',
        'version': '2.1.9',
        'origin': 'bundled',
        'reviewed': true,
        'vendor': 'Anthropic',
        'terms': 'https://example.test/terms',
        'approved': true,
        'sources': ['example.test'],
      },
    ],
  },
};
final everything = <String, Object>{'admin/agent-runtime': runtime()};

const storePageParts = 3;

void checkStorePages(int part) {
  group('A store build offers nothing to install on', () {
    for (final (at, page) in phonePages.indexed) {
      if (at % storePageParts != part - 1) continue;
      testWidgets(page.name, (tester) async {
        await visitPage(tester, page, const Size(402, 3200), (tour) async {
          var opened = true;
          try {
            await page.open(tour);
          } on StateError catch (_) {
            opened = false;
          }
          expect(opened, !absentInStores.contains(page.name));
          await offersNothing(tour, {...?aboutTheServerItself[page.name]});
        });
      });
    }
  });
}

Future<void> visitPage(
  WidgetTester tester,
  PhonePage page,
  Size screen,
  Future<void> Function(PhoneTour tour) body, {
  bool store = true,
}) => PhoneTour.run(
  tester,
  body,
  screen: screen,
  state: page.state,
  signedOut: page.signedOut,
  welcomed: page.welcomed,
  path: page.path,
  layout: page.layout,
  replies: {...everything, ...page.replies},
  music: page.sampleMusic,
  store: store,
);

Future<void> expandAll(PhoneTour tour) async {
  final folded = find.byWidgetPredicate(
    (widget) => widget is Semantics && widget.properties.expanded == false,
  );
  for (var i = folded.evaluate().length - 1; i >= 0; i--) {
    final one = folded.hitTestable();
    if (i >= one.evaluate().length) continue;
    await tour.tester.tap(one.at(i), warnIfMissed: false);
    await tour.settle(3);
  }
}

Set<String> offersIn(PhoneTour tour) => {
  for (final label in tour.labels)
    if (offers.contains(label) ||
        offers.any((offer) => label.startsWith('$offer, ')) ||
        offering.hasMatch(label) && !harmless.contains(label))
      label,
};

Future<void> offersNothing(
  PhoneTour tour, [
  Set<String> known = const {},
]) async {
  expect(offersIn(tour), known);
  await expandAll(tour);
  expect(offersIn(tour), known);
}
