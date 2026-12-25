import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/owner_place.dart';
import 'package:wordperch_playground/domain/server_care.dart';
import 'package:wordperch_playground/domain/server_matter.dart';
import 'package:wordperch_playground/reader/market/item_page.dart';
import 'package:wordperch_playground/reader/server/home_card.dart';
import 'package:wordperch_playground/reader/server/moment.dart';
import 'package:wordperch_playground/reader/server/settings_list.dart';

import 'support/phone_tour.dart';
import 'support/plugin_pages.dart';
import 'support/server_inventory.dart';
import 'support/update_pages.dart';

ServerAlert _alert(String kind) => ServerAlert.from({
  'id': kind,
  'kind': kind,
  'since': 0,
  'action': 'open_backups',
});

final _scenarios = {
  for (final scenario in [calmServer, ...serverScenarios])
    scenario.name: scenario,
};

const _backingUp = {
  'GET admin/backups': {
    'backups': <Json>[],
    'nightly': true,
    'running': {'state': 'running', 'done': 1, 'total': 4},
  },
};

const _never = {
  'GET admin/backups': {'backups': <Json>[], 'nightly': true},
};

Future<void> _open(
  WidgetTester tester,
  String scenario,
  Future<void> Function(PhoneTour tour) body, {
  Map<String, Object> replies = const {},
  Size screen = const Size(402, 874),
  double scale = 1,
  String look = 'DARK',
  int hour = 10,
  bool still = false,
}) {
  if (still) {
    tester.platformDispatcher.accessibilityFeaturesTestValue =
        const FakeAccessibilityFeatures(disableAnimations: true);
    addTearDown(tester.platformDispatcher.clearAccessibilityFeaturesTestValue);
  }
  final shown = _scenarios[scenario]!;
  return runZoned(
    () => PhoneTour.run(
      tester,
      body,
      screen: screen,
      textScale: scale,
      appearance: look,
      state: shown.state,
      path: const ['admin'],
      replies: {...shown.replies, ...replies},
    ),
    zoneValues: {HomeMoment: () => DateTime(2026, 3, 28, hour)},
  );
}

Future<void> _wait(WidgetTester tester, int seconds) async {
  for (var i = 0; i < seconds * 20; i++) {
    await tester.pump(const Duration(milliseconds: 50));
  }
}

String _picture(WidgetTester tester) => tester
    .widgetList<Semantics>(
      find.descendant(
        of: find.byType(SceneCard),
        matching: find.byType(Semantics),
      ),
    )
    .firstWhere((said) => said.properties.image ?? false)
    .properties
    .label!;

String? _problems(WidgetTester tester) => tester
    .widget<SettingsLine>(find.widgetWithText(SettingsLine, 'Problems'))
    .value;

String _title(WidgetTester tester) =>
    tester.widget<CardWords>(find.byType(CardWords)).title;

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('trouble comes before what is left to set up, and news comes last', () {
    final matters = serverMatters(
      [_alert('server_update'), _alert('disk_full')],
      const [ServerNeed.people],
    );
    expect(matters.map((matter) => matter.id), [
      'disk_full',
      'people',
      'server_update',
    ]);
  });

  for (final scenario in _scenarios.keys) {
    testWidgets('$scenario fits in both looks and at twice the text size', (
      tester,
    ) async {
      for (final look in ['DARK', 'PAPER']) {
        for (final scale in [1.0, 2.0]) {
          await _open(
            tester,
            scenario,
            look: look,
            scale: scale,
            still: true,
            screen: Size(scale == 1 ? 402 : 320, 874),
            (tour) async => expect(tester.takeException(), isNull),
          );
        }
      }
    });
  }

  for (final (scenario, replies, hour, title, picture) in [
    (
      'all is well',
      const <String, Object>{},
      10,
      'Everything’s fine',
      'A bird sits on its open book.',
    ),
    (
      'all is well',
      const <String, Object>{},
      23,
      'Everything’s fine',
      'It’s night. The bird is asleep on its book.',
    ),
    (
      'server_update',
      const <String, Object>{},
      23,
      'A new version is here',
      'The bird holds a letter in its beak.',
    ),
    (
      'backup_failed',
      const <String, Object>{},
      23,
      'The last backup didn’t finish',
      'The bird is looking at you.',
    ),
    (
      'backup_failed',
      _backingUp,
      10,
      'Backing up',
      'Letters rise from the bird’s book.',
    ),
    (
      'the check fails',
      const <String, Object>{},
      10,
      'Couldn’t check your server',
      'The bird is looking at you. Its book has gone dark.',
    ),
    (
      'no library',
      const <String, Object>{},
      10,
      'Your server is ready',
      'A bird sits on its open book.',
    ),
  ]) {
    testWidgets('$scenario at $hour is told as "$title" and "$picture"', (
      tester,
    ) async {
      await _open(tester, scenario, replies: replies, hour: hour, (_) async {
        expect(_title(tester), title);
        expect(_picture(tester), picture);
      });
    });
  }

  for (final (name, state, title, note, picture) in [
    (
      'an update',
      updateChange('trying', percent: 38),
      'Updating to WordPerch 0.2.0',
      'Trying the new version on a copy first. Everyone can keep reading.',
      'Letters rise from the bird’s book.',
    ),
    (
      'going back',
      updateChange('restarting', kind: 'back'),
      'Going back to WordPerch 0.1.0',
      'Your server is restarting. This page carries on by itself.',
      'Letters rise from the bird’s book.',
    ),
  ]) {
    testWidgets('$name shows on Your server, before any warning', (
      tester,
    ) async {
      await _open(
        tester,
        'disk_full',
        replies: {
          'GET admin/server-update': updateState(newer: true, more: state),
        },
        (_) async {
          expect(_title(tester), title);
          expect(_picture(tester), picture);
          expect(find.text(note), findsOne);
          expect(find.text('Updating now'), findsOne);
          expect(find.byType(CardProgress), findsOne);
          expect(find.text('Your server is 93% full'), findsOne);
          final buttons = tester.widgetList<CardLater>(find.byType(CardLater));
          expect(buttons.map((button) => button.run).nonNulls, isEmpty);
        },
      );
    });
  }

  testWidgets('a broken plugin is named, counted and leads to its page', (
    tester,
  ) async {
    const broken = {
      'id': 'plugin_failed:openlibrary',
      'kind': 'plugin_failed',
      'name': 'Open Library',
      'action': 'open_plugins',
      'since': 0,
    };
    for (final aside in [false, true]) {
      await _open(
        tester,
        'all is well',
        replies: {
          'GET admin/alerts': {
            'alerts': [if (!aside) broken],
            'setAside': [if (aside) broken],
          },
          'GET admin/marketplace': pluginWaiting,
        },
        (tour) async {
          expect(find.text('Everything’s fine'), findsNothing);
          expect(_problems(tester), '1');
          if (aside) return;
          expect(_title(tester), 'Open Library stopped working');
          expect(_picture(tester), 'The bird is looking at you.');
          await tour.tap('See what’s wrong');
          expect(find.byType(PluginItemPage), findsOne);
        },
      );
    }
  });

  testWidgets('a warning this app does not know is still a warning', (
    tester,
  ) async {
    await _open(
      tester,
      'all is well',
      replies: {
        'GET admin/alerts': {
          'alerts': [
            {
              'id': 'roof_leaks:',
              'kind': 'roof_leaks',
              'action': 'open_roof',
              'since': 0,
            },
          ],
          'setAside': <Json>[],
        },
      },
      (tour) async {
        expect(find.text('Everything’s fine'), findsNothing);
        expect(
          _title(tester),
          'Your server has a warning this app doesn’t know',
        );
        expect(_problems(tester), '1');
        await tour.tap('Open Problems');
        expect(
          find.text('Your server has a warning this app doesn’t know'),
          findsOne,
        );
      },
    );
  });

  testWidgets('an update that failed and the address lead to their pages', (
    tester,
  ) async {
    for (final (alert, title, action, page) in [
      (
        ('update_failed', '0.2.0', 'open_update'),
        'The update to WordPerch 0.2.0 didn’t work',
        'Open Updates',
        'Updates',
      ),
      (
        ('address_trouble', 'tailscale_removed', 'open_address'),
        'Your server can’t be reached away from home',
        'See the address',
        'Secure address',
      ),
    ]) {
      final (kind, name, fix) = alert;
      await _open(
        tester,
        'all is well',
        replies: {
          'GET admin/alerts': {
            'alerts': [
              {
                'id': kind,
                'kind': kind,
                'since': 0,
                'name': name,
                'action': fix,
              },
            ],
            'setAside': <Json>[],
          },
        },
        (tour) async {
          expect(_title(tester), title);
          expect(_problems(tester), '1');
          await tour.tap(action);
          expect(find.text(page), findsWidgets);
          expect(find.text('Your server'), findsNothing);
        },
      );
    }
  });

  testWidgets('a screen reader hears the news without looking for it', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    await _open(tester, 'backup_failed', still: true, (_) async {
      final title = tester.getSemantics(
        find.text('The last backup didn’t finish'),
      );
      final flags = title.getSemanticsData().flagsCollection;
      expect(flags.isLiveRegion, isTrue);
      expect(flags.isHeader, isTrue);
    });
    semantics.dispose();
  });

  testWidgets('the page rests once the bird has settled', (tester) async {
    await _open(tester, 'all is well', (_) async {
      expect(tester.binding.transientCallbackCount, greaterThan(0));
      await _wait(tester, 11);
      expect(tester.binding.transientCallbackCount, 0);
    });
  });

  testWidgets('nothing moves with Reduce Motion', (tester) async {
    await _open(tester, 'server_update', still: true, (_) async {
      await _wait(tester, 1);
      expect(tester.binding.transientCallbackCount, 0);
    });
  });

  testWidgets('no backup is told, never guessed', (tester) async {
    await _open(tester, 'all is well', replies: _never, (_) async {
      expect(find.text('No backup yet'), findsOne);
      expect(find.textContaining('ast night'), findsNothing);
      expect(find.textContaining('onight'), findsNothing);
    });
  });

  testWidgets('what can’t be loaded is left out', (tester) async {
    await _open(
      tester,
      'all is well',
      replies: {
        for (final path in ['backups', 'alerts', 'server-update'])
          'GET admin/$path': () => throw const ApiFailure(0, 'offline'),
      },
      (_) async {
        for (final name in ['Backups', 'Problems', 'Updates']) {
          final row = find.widgetWithText(SettingsLine, name);
          expect(tester.widget<SettingsLine>(row).value, isNull, reason: name);
        }
      },
    );
  });

  testWidgets('a server out of reach offers to look again', (tester) async {
    var away = true;
    await _open(
      tester,
      'all is well',
      replies: {
        'GET admin/overview': () =>
            away ? throw const ApiFailure(0, 'offline') : null,
      },
      (tour) async {
        expect(_title(tester), 'Can’t reach your server');
        away = false;
        await tour.tap('Try again');
        expect(_title(tester), 'Everything’s fine');
      },
    );
  });
}
