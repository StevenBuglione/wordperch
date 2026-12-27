import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/server_updates.dart';
import 'package:wordperch_playground/reader/server/home_card.dart';
import 'package:wordperch_playground/reader/server/moment.dart';

import 'support/phone_tour.dart';
import 'support/steady_binding.dart';
import 'support/update_pages.dart';

final _pictures = Platform.environment['PAGE_PICTURES'];

const _looks = [
  (name: 'dark', appearance: 'DARK', scale: 1.0),
  (name: 'light', appearance: 'PAPER', scale: 1.0),
  (name: 'large', appearance: 'DARK', scale: 2.0),
];

Future<void> _on(
  WidgetTester tester,
  FakeUpdates server,
  Future<void> Function(PhoneTour tour) body, {
  List<String> path = const ['admin', 'updates'],
  Map<String, Object> more = const {},
}) => PhoneTour.run(
  tester,
  (tour) async {
    await tour.visit(path);
    await body(tour);
  },
  screen: const Size(402, 874),
  replies: {...server.replies, ...more},
);

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(() async {
    await PhoneTour.loadFonts();
    for (final family in ['CupertinoSystemText', 'CupertinoSystemDisplay']) {
      final font = FontLoader(family)
        ..addFont(rootBundle.load('assets/inter.ttf'));
      await font.load();
    }
  });

  test('a change this app has no word for is still followed', () {
    final update = ServerUpdate.from(
      updateState(newer: true, more: updateChange('polishing', percent: 5)),
    );
    expect(update.changing, isTrue);
    expect(update.change?.state, ChangeState.preparing);
  });

  test('the reasons this app words are ones a server can give', () {
    final words = File(
      'lib/reader/admin/update_words.dart',
    ).readAsStringSync().split('String? updateFault').last;
    final worded = {
      for (final found in RegExp(r"'([a-z_]+)'").allMatches(words)) found[1]!,
    };
    final list = File(
      '../../docs/v2.0/platform/server-errors.md',
    ).readAsStringSync();
    expect(worded, hasLength(greaterThan(8)));
    expect(worded.where((code) => !list.contains('| `$code` |')), isEmpty);
  });

  test('a server from before this page has only its version to show', () {
    final update = ServerUpdate.from({
      'current': '0.1.0',
      'newer': false,
      'checks': true,
      'install': 'other',
    });
    expect((update.managed, update.automatic), (false, null));
    expect(update.whatsNew, isEmpty);
    expect((update.back, update.change), (null, null));
  });

  test('a version that failed stops being news once a later one is out', () {
    final later = {...updateFailed, 'latest': '0.3.0'};
    expect(ServerUpdate.from(updateFailed).trouble, isNotNull);
    expect(ServerUpdate.from(later).trouble, isNull);
  });

  test('a server that stays away is not waited for without a word', () {
    final start = DateTime(2026);
    final absence = Absence()..missed(start);
    expect(absence.tooLong(start.add(const Duration(minutes: 9))), isFalse);
    absence.missed(start.add(const Duration(minutes: 5)));
    expect(absence.tooLong(start.add(const Duration(minutes: 10))), isTrue);
    absence.ended();
    expect(absence.away, isFalse);
  });

  testWidgets('an update asks first and names only the version', (
    tester,
  ) async {
    final server = FakeUpdates(updateState(newer: true));
    await _on(tester, server, (tour) async {
      for (final line in updateNews) {
        expect(find.text(line), findsOneWidget);
      }
      await tour.steps(['Update now', 'Cancel']);
      expect(server.asked, isEmpty);
      server.state = updateState(newer: true, more: updateChange('asked'));
      await tour.steps(['Update now', 'Update']);
      expect(server.asked.single.$1, 'POST');
      expect(server.asked.single.$2, '');
      expect(server.asked.single.$3, {'version': '0.2.0'});
      expect(find.text('Updating to WordPerch 0.2.0'), findsOneWidget);
    });
  });

  testWidgets('the page carries on across the restart', (tester) async {
    final server = FakeUpdates(
      updateState(newer: true, more: updateChange('backingUp', percent: 56)),
    );
    await _on(tester, server, (tour) async {
      server.silent = true;
      await tour.settle(20);
      expect(find.textContaining('is restarting'), findsOneWidget);
      expect(find.text('Updating to WordPerch 0.2.0'), findsOneWidget);
      server
        ..silent = false
        ..state = updateState(
          updated: true,
          more: {...updateChange('done', percent: 100), ...updateBack()},
        );
      await tour.settle(40);
      expect(find.text('Your server is up to date'), findsOneWidget);
      expect(find.text('New in this version'), findsOneWidget);
    });
  });

  testWidgets('what the version before had no place for is said to be back', (
    tester,
  ) async {
    for (final (count, said) in [
      (0, null),
      (1, '1 thing the version before had no place for is back.'),
      (3, '3 things the version before had no place for are back.'),
    ]) {
      final change =
          updateChange('done', percent: 100)['change'] as Map<String, dynamic>;
      final state = updateState(
        updated: true,
        more: {
          'change': {...change, 'returned': count},
        },
      );
      await _on(tester, FakeUpdates(state), (tour) async {
        expect(
          find.textContaining('had no place for'),
          said == null ? findsNothing : findsOneWidget,
        );
        if (said != null) expect(find.text(said), findsOneWidget);
      });
    }
  });

  testWidgets('a version that did not work says who runs now and why', (
    tester,
  ) async {
    await _on(tester, FakeUpdates(updateFailed), (tour) async {
      expect(find.text('WordPerch 0.2.0 didn’t work'), findsOneWidget);
      expect(
        find.textContaining('went back to 0.1.0 by itself'),
        findsOneWidget,
      );
      expect(find.textContaining('didn’t answer'), findsOneWidget);
      expect(find.text('Try again'), findsOneWidget);
      expect(find.text('Update now'), findsNothing);
    });
    await _on(tester, FakeUpdates(updateRefused), (tour) async {
      expect(find.textContaining('nothing was changed'), findsOneWidget);
      expect(find.textContaining('enough free space'), findsOneWidget);
    });
  });

  testWidgets(
    'a version someone went back from is offered but not for tonight',
    (tester) async {
      for (final (aside, said, unsaid) in [
        (true, 'won’t try this version again', 'updates by itself tonight'),
        (false, 'updates by itself tonight', 'won’t try this version again'),
      ]) {
        final state = updateState(
          newer: true,
          more: {
            ...updateChange('done', percent: 100, kind: 'back'),
            'setAside': aside,
          },
        );
        await _on(tester, FakeUpdates(state), (tour) async {
          expect(find.textContaining(said), findsOneWidget);
          expect(find.textContaining(unsaid), findsNothing);
          expect(find.text('Update now'), findsOneWidget);
        });
      }
    },
  );

  testWidgets('going back says what happens to newer writing', (tester) async {
    for (final (keeps, told) in [
      (true, 'Everything written since the update stays'),
      (false, 'What readers wrote since the update comes along'),
    ]) {
      final server = FakeUpdates(
        updateState(updated: true, more: updateBack(keepsWriting: keeps)),
      );
      await _on(tester, server, (tour) async {
        await tour.tap('Go back to 0.1.0');
        expect(find.textContaining(told), findsOneWidget);
        expect(server.asked, isEmpty);
        server.state = updateState(
          updated: true,
          more: updateChange('asked', kind: 'back'),
        );
        await tour.tap('Go back');
        expect(server.asked.single.$2, '/back');
        expect(server.asked.single.$3, {'version': '0.1.0'});
        expect(find.text('Going back to WordPerch 0.1.0'), findsOneWidget);
      });
    }
  });

  testWidgets('a version without notes has no section about them', (
    tester,
  ) async {
    final state = {...updateState(newer: true), 'whatsNew': <String>[]};
    await _on(tester, FakeUpdates(state), (tour) async {
      expect(find.text('Update now'), findsOneWidget);
      expect(find.text('What’s new'), findsNothing);
      expect(find.text('Read more'), findsNothing);
    });
  });

  testWidgets('a reader who follows a link is told who can, without a code', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      (tour) async {
        for (final path in [
          ['admin'],
          ['admin', 'updates'],
        ]) {
          await tour.visit(path);
          expect(
            find.text('Only an admin can manage this server'),
            findsOneWidget,
          );
          expect(find.byType(TextField), findsNothing);
          expect(find.bySemanticsLabel('Back'), findsWidgets);
        }
      },
      screen: const Size(402, 874),
      state: 'account',
    );
  });

  testWidgets('the way back for someone who runs the server stays in Help', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      (tour) async {
        await tour.visit(['settings']);
        await tour.steps(['Help', 'I run this server']);
        expect(find.byType(TextField), findsOneWidget);
      },
      screen: const Size(402, 874),
      state: 'account',
    );
  });

  testWidgets('the bird and the words tell the same state', (tester) async {
    for (final (state, title, picture) in [
      (updateState(), 'Your server is up to date', 'A bird sits'),
      (updateState(newer: true), 'WordPerch 0.2.0', 'holds a letter'),
      (
        updateState(newer: true, more: updateChange('checking')),
        'Updating to WordPerch 0.2.0',
        'Letters rise',
      ),
      (updateFailed, 'WordPerch 0.2.0 didn’t work', 'looking at you'),
    ]) {
      await runZoned(
        () => _on(tester, FakeUpdates(state), (_) async {
          final card = find.byType(SceneCard);
          expect(tester.widget<SceneCard>(card).picture, contains(picture));
          expect(
            find.descendant(of: card, matching: find.text(title)),
            findsOne,
          );
        }),
        zoneValues: {HomeMoment: () => DateTime(2026, 3, 28, 10)},
      );
    }
  });

  testWidgets('a screen reader hears each step of an update', (tester) async {
    final semantics = tester.ensureSemantics();
    final server = FakeUpdates(
      updateState(newer: true, more: updateChange('trying', percent: 38)),
    );
    await _on(tester, server, (tour) async {
      final step = find.textContaining('Trying the new version');
      final heard = tester.getSemantics(step).getSemanticsData();
      expect(heard.flagsCollection.isLiveRegion, isTrue);
      final bar = tester.getSemantics(find.byType(LinearProgressIndicator));
      expect(bar.label, 'Updating to WordPerch 0.2.0');
      expect(bar.value, contains('38'));
    });
    semantics.dispose();
  });

  testWidgets('one switch turns updates at night off', (tester) async {
    final server = FakeUpdates(updateState());
    await _on(tester, server, (tour) async {
      server.state = updateState(automatic: false);
      await tour.tap('Update automatically');
      expect(server.asked.single.$2, '/automatic');
      expect(server.asked.single.$3, {'on': false});
    });
  });

  testWidgets('a server that cannot replace itself offers no button', (
    tester,
  ) async {
    final server = FakeUpdates(
      updateState(newer: true, install: 'container', automatic: null),
    );
    await _on(tester, server, (tour) async {
      for (final word in ['Update now', 'Update automatically']) {
        expect(find.text(word), findsNothing);
      }
      await tour.tap('How to update');
      expect(find.textContaining('docker compose pull'), findsOneWidget);
    });
  });

  testWidgets('a server from before Updates shows its version and no button', (
    tester,
  ) async {
    for (final newer in [false, true]) {
      final state = updateState(newer: newer, install: 'other')
        ..remove('whatsNew')
        ..remove('automatic');
      await _on(tester, FakeUpdates(state), (tour) async {
        expect(find.textContaining(newer ? '0.2.0' : '0.1.0'), findsWidgets);
        for (final word in [
          'What’s new',
          'Update now',
          'Update automatically',
        ]) {
          expect(find.text(word), findsNothing);
        }
        expect(tester.takeException(), isNull);
      });
    }
  });

  testWidgets('an install this app has no word for shows the version alone', (
    tester,
  ) async {
    final server = FakeUpdates(updateState(newer: true, install: 'orchard'));
    await _on(tester, server, (tour) async {
      expect(find.textContaining('0.2.0'), findsWidgets);
      expect(find.text('Update now'), findsNothing);
      expect(find.text('Update automatically'), findsNothing);
    });
  });

  testWidgets('a refusal is told in plain words and changes nothing', (
    tester,
  ) async {
    final server = FakeUpdates(updateState(newer: true))
      ..refusal = http.Response(
        '{"code":"version_changed","error":"x"}',
        409,
        headers: {'content-type': 'application/json'},
      );
    await _on(tester, server, (tour) async {
      await tour.steps(['Update now', 'Update']);
      expect(
        find.textContaining('There’s another version now'),
        findsOneWidget,
      );
      expect(find.text('Update now'), findsOneWidget);
    });
  });

  testWidgets('Your server leads to the page', (tester) async {
    final server = FakeUpdates(updateState(newer: true));
    await _on(tester, server, (tour) async {
      expect(find.text('0.2.0 available'), findsOneWidget);
      await tour.tap('Updates');
      expect(find.text('Update now'), findsOneWidget);
    }, path: ['admin']);
  });

  for (final page in updatePages) {
    for (final look in _looks) {
      testWidgets('${page.name}, ${look.name}', (tester) async {
        await PhoneTour.run(
          tester,
          (tour) async {
            await page.open(tour);
            expect(tester.takeException(), isNull);
            if (_pictures == null) return;
            await tour.loadPictures();
            final name = page.name
                .toLowerCase()
                .replaceAll(',', '')
                .replaceAll(' ', '-');
            await tour.photograph('$_pictures/$name-${look.name}.png');
          },
          screen: const Size(402, 874),
          appearance: look.appearance,
          textScale: look.scale,
          state: page.state,
          replies: page.replies,
        );
      });
    }
  }
}
