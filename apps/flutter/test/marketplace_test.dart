import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/marketplace.dart';

Map<String, dynamic> sample(
  String id,
  String state, {
  String category = 'AI',
  String? installed,
  List<String> asks = const [],
}) => {
  'id': id,
  'name': id,
  'icon': id,
  'category': category,
  'summary': 'One line',
  'maker': 'WordPerch',
  'version': '1.1.0',
  'installed': ?installed,
  'size': 61000,
  'gets': <String>[],
  'know': <String>[],
  'sees': <String>[],
  'permissions': <String>[],
  'reviewed': true,
  'state': state,
  'asks': asks,
};

MarketplaceItem item(String state, {String? installed, String? program}) =>
    MarketplaceItem.fromJson({
      ...sample('one', state, installed: installed),
      if (installed != null)
        'program': {
          'id': 'codex',
          'name': 'ChatGPT',
          'vendor': 'OpenAI',
          'provider': 'codex',
          'terms': 'https://example.test/terms',
          'accepted': true,
          'version': '0.180.0',
          'installed': ?program,
        },
    });

MarketplaceProgress progress(
  List<String> states, {
  int? received,
  int? total,
}) => MarketplaceProgress.fromJson({
  'steps': [
    for (final (i, state) in states.indexed)
      {
        'step': const ['PLUGIN', 'DOWNLOAD', 'PREPARE', 'CHECK', 'SIGN_IN'][i],
        'state': state,
      },
  ],
  'received': ?received,
  'total': ?total,
});

Map<String, dynamic> change(
  String id, {
  List<String> asks = const [],
  bool later = false,
  bool rejected = false,
}) => {
  'kind': 'PLUGIN',
  'id': id,
  'name': id,
  'icon': id,
  'from': '1.0.0',
  'to': '1.1.0',
  'permissions': <String>[],
  'asks': asks,
  'automatic': true,
  'rejected': rejected,
  'later': later,
};

void main() {
  test('each state offers the one thing to do next', () {
    expect(
      {
        for (final state in MarketplaceState.values)
          state: item(state.wire).next,
      },
      {
        MarketplaceState.get: MarketplaceAction.get,
        MarketplaceState.installing: MarketplaceAction.follow,
        MarketplaceState.stopped: MarketplaceAction.retry,
        MarketplaceState.installed: MarketplaceAction.open,
        MarketplaceState.update: MarketplaceAction.update,
        MarketplaceState.needsApproval: MarketplaceAction.approve,
        MarketplaceState.needsSettings: MarketplaceAction.open,
        MarketplaceState.off: MarketplaceAction.open,
        MarketplaceState.failed: MarketplaceAction.open,
        MarketplaceState.blocked: MarketplaceAction.open,
        MarketplaceState.unavailable: MarketplaceAction.open,
      },
    );
  });

  test('an unfinished AI install is not yet installed', () {
    expect(item('INSTALLING', installed: '1.0.0').isInstalled, isFalse);
    expect(item('STOPPED', installed: '1.0.0').isInstalled, isFalse);
    expect(item('UPDATE', installed: '1.0.0').isInstalled, isTrue);
    expect(item('GET').isInstalled, isFalse);
  });

  test('an AI that is being updated stays under Installed', () {
    final updating = item('INSTALLING', installed: '1.0.0', program: '0.177.4');
    expect(updating.isUpdating, isTrue);
    expect(updating.isInstalled, isTrue);
    expect(updating.next, MarketplaceAction.follow);
    expect(item('INSTALLING', installed: '1.0.0').isUpdating, isFalse);
  });

  test('categories keep one order and leave out the empty ones', () {
    final found = Marketplace.fromJson({
      'items': [
        sample(
          'details',
          'INSTALLED',
          category: 'BOOK_DETAILS',
          installed: '1',
        ),
        sample('chat', 'INSTALLING', installed: '1'),
        sample('stump', 'GET', category: 'LIBRARIES'),
      ],
      'unread': <Object>[],
    });
    final shelves = MarketplaceShelves(found);
    expect(shelves.categories.keys, [
      MarketplaceCategory.ai,
      MarketplaceCategory.libraries,
    ], reason: 'an installed plugin is listed once, under Installed');
    expect(shelves.installed.single.id, 'details');
    expect(shelves.busy, isTrue);
  });

  test('a plugin that was on before is listed once, above the rest', () {
    final found = Marketplace.fromJson({
      'items': [
        {...sample('kavita', 'GET', category: 'LIBRARIES'), 'missing': true},
        {...sample('lab', 'UNAVAILABLE'), 'missing': true},
        {...sample('coming', 'INSTALLING'), 'missing': true},
        {...sample('back', 'INSTALLED', installed: '1'), 'missing': true},
      ],
      'unread': <Object>[],
    });
    for (final store in [false, true]) {
      final shelves = MarketplaceShelves(
        found,
        powers: PluginPowers(store: store),
      );
      expect(shelves.missing.map((item) => item.id), ['kavita', 'lab']);
      expect(shelves.missing.map((item) => item.needsItsFile), [false, true]);
      expect(shelves.categories[MarketplaceCategory.libraries], isNull);
      expect(shelves.installed.single.id, 'back');
    }
  });

  test('only an AI that is not there yet is offered in the AI settings', () {
    final found = Marketplace.fromJson({
      'items': [
        sample('ready', 'INSTALLED', installed: '1'),
        sample('new', 'GET'),
        sample('half', 'STOPPED', installed: '1'),
        sample('bad', 'BLOCKED'),
        sample('stump', 'GET', category: 'LIBRARIES'),
      ],
      'unread': <Object>[],
    });
    expect(aiToAdd(found).map((item) => item.id), ['new', 'half']);
  });

  test('a download shows its share only once the vendor says the total', () {
    const states = ['DONE', 'NOW', 'WAITING', 'WAITING', 'WAITING'];
    final known = progress(states, received: 96000000, total: 143000000);
    expect(known.downloading, isTrue);
    expect(known.fraction, closeTo(.67, .01));
    expect(progress(states, received: 96000000).fraction, isNull);
    expect(progress(states, received: 5, total: 0).fraction, isNull);
    final failed = progress([
      'DONE',
      'STOPPED',
      'WAITING',
      'WAITING',
      'WAITING',
    ]);
    expect(failed.downloading, isFalse);
    expect(failed.current?.step, MarketplaceStepName.download);
  });

  test('sizes read as people say them', () {
    expect([0, 61000, 214000, 9600000, 96400000, 143000000].map(megabytes), [
      '0',
      '0.1',
      '0.2',
      '9.6',
      '96',
      '143',
    ]);
  });

  test(
    'an update that asks for more waits apart from the ones that do not',
    () {
      final shelves = UpdateShelves(
        PluginUpdates.fromJson({
          'automatic': false,
          'available': [
            change('asks', asks: ['Connect to example.test']),
            change('later', asks: ['Read the text of your books'], later: true),
            change('plain'),
            change('again'),
            change('back', rejected: true),
          ],
          'recent': <Object>[],
        }),
      );
      expect(shelves.waiting.single.id, 'asks');
      expect(shelves.putOff.single.id, 'later');
      expect(shelves.ready.map((one) => one.id), ['plain', 'again', 'back']);
      expect(shelves.count, 4);
      expect(shelves.several, isTrue);
    },
  );
}
