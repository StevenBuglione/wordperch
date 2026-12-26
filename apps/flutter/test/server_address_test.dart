import 'dart:io';

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' show RichText;
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/address_lines.dart';

import 'support/address_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

final _pictures = Platform.environment['PAGE_PICTURES'];

const _looks = [
  (name: 'dark', appearance: 'DARK', scale: 1.0),
  (name: 'light', appearance: 'PAPER', scale: 1.0),
  (name: 'large', appearance: 'DARK', scale: 2.0),
];

Future<void> _on(
  WidgetTester tester,
  FakeAddress server,
  Future<void> Function(PhoneTour tour) body, {
  List<String> path = const ['admin', 'address'],
  Map<String, Object> more = const {},
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  (tour) async {
    await tour.visit(path);
    await body(tour);
  },
  screen: const Size(402, 874),
  textScale: textScale,
  replies: {...server.replies, ...more},
);

Json _alerts(String kind, String name) => {
  'alerts': [
    {
      'id': '$kind:',
      'kind': kind,
      'since': 5,
      'name': name,
      'action': 'open_address',
    },
  ],
  'setAside': <Json>[],
};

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

  testWidgets('only my devices is chosen until someone picks family', (
    tester,
  ) async {
    final server = FakeAddress(addressOff);
    await _on(tester, server, (tour) async {
      server.state = addressState('starting', percent: 5);
      await tour.tap('Make a secure address');
      expect(server.chosen, [
        {'reach': 'private'},
      ]);
      expect(find.text('Starting'), findsOneWidget);

      server.state = addressSignIn;
      await tour.settle(20);
      expect(find.text('Open Tailscale'), findsOneWidget);

      server.state = addressReady();
      await tour.settle(20);
      expect(find.text(breakable(samplePlace)), findsOneWidget);
      final looks = server.looks;
      await tour.settle(60);
      expect(server.looks, looks);
    });
  });

  testWidgets('family is told about the internet before anything changes', (
    tester,
  ) async {
    final server = FakeAddress(addressOff);
    await _on(tester, server, (tour) async {
      await tour.steps(['Family too', 'Make a secure address']);
      expect(find.textContaining('Anyone on the internet'), findsOneWidget);
      await tour.tap('Cancel');
      expect(server.chosen, isEmpty);

      server.state = addressState('starting', reach: 'public', percent: 5);
      await tour.steps(['Make a secure address', 'Continue']);
      expect(server.chosen, [
        {'reach': 'public'},
      ]);
    });
  });

  testWidgets('changing who can connect asks first, both ways', (tester) async {
    final server = FakeAddress(addressReady());
    await _on(tester, server, (tour) async {
      await tour.steps(['Family too', 'Cancel']);
      expect(server.chosen, isEmpty);
      server.state = addressReady(reach: 'public');
      await tour.steps(['Family too', 'Continue']);
      await tour.tap('Just my devices');
      expect(find.text('Only your own devices?'), findsOneWidget);
      await tour.tap('Cancel');
      expect(server.chosen, [
        {'reach': 'public'},
      ]);
    });
  });

  testWidgets('an address someone set up is shown and nothing else', (
    tester,
  ) async {
    final server = FakeAddress({
      ...addressOff,
      'ownAddress': 'https://books.example.com',
    });
    await _on(tester, server, (tour) async {
      expect(find.text(breakable('books.example.com')), findsOneWidget);
      for (final word in ['Family too', 'Make a secure address', 'Turn off']) {
        expect(find.text(word), findsNothing);
      }
    });
  });

  testWidgets('a long address breaks after a mark and is copied whole', (
    tester,
  ) async {
    await _on(tester, FakeAddress(addressReady()), (tour) async {
      final copied = <Object?>[];
      final messages = tester.binding.defaultBinaryMessenger;
      messages.setMockMethodCallHandler(SystemChannels.platform, (call) async {
        if (call.method == 'Clipboard.setData') {
          copied.add((call.arguments as Map)['text']);
        }
        return null;
      });
      addTearDown(
        () => messages.setMockMethodCallHandler(SystemChannels.platform, null),
      );

      final shown = breakable(samplePlace);
      final drawn = tester.renderObject<RenderParagraph>(
        find.descendant(
          of: find.text(shown),
          matching: find.byType(RichText),
          matchRoot: true,
        ),
      );
      double? line;
      var lines = 1, before = '';
      for (final (index, letter) in shown.split('').indexed) {
        if (letter == lineBreak) continue;
        final top = drawn
            .getBoxesForSelection(
              TextSelection(baseOffset: index, extentOffset: index + 1),
            )
            .first
            .top;
        if (line != null && top > line + 4) {
          lines++;
          expect(before, anyOf('.', '-'));
        }
        line = top;
        before = letter;
      }
      expect(lines, greaterThan(1));

      await tour.tap('Copy the address');
      expect(copied, [sampleOrigin]);
    }, textScale: 2);
  });

  testWidgets('a sign-in can be renewed before and after it ends', (
    tester,
  ) async {
    for (final state in [
      addressReady(endsSoon: true, days: 9),
      addressTrouble('tailscale_sign_in_ended'),
      addressTrouble('tailscale_removed'),
    ]) {
      final server = FakeAddress(state);
      await _on(tester, server, (tour) async {
        server.state = {...addressSignIn, 'origin': sampleOrigin};
        await tour.tap('Sign in again');
        expect(server.chosen, [
          {'reach': 'private'},
        ]);
        expect(find.text('Open Tailscale'), findsOneWidget);
        expect(find.text('Stop'), findsNothing);
      });
    }
  });

  testWidgets('a problem this app has no words for is told by the server', (
    tester,
  ) async {
    final server = FakeAddress(addressTrouble('something_new'));
    await _on(tester, server, (tour) async {
      expect(find.text('What the server says.'), findsOneWidget);
      expect(find.text('Try again'), findsOneWidget);
      server.state = addressReady();
      await tour.settle(140);
      expect(find.text(breakable(samplePlace)), findsOneWidget);
      expect(find.text('Try again'), findsNothing);
    });
  });

  testWidgets('the page waits while the server restarts', (tester) async {
    final server = FakeAddress(addressState('checking', percent: 85));
    await _on(tester, server, (tour) async {
      server.silent = true;
      await tour.settle(20);
      expect(find.textContaining('isn’t answering'), findsOneWidget);
      server
        ..silent = false
        ..state = addressReady();
      await tour.settle(40);
      expect(find.text(breakable(samplePlace)), findsOneWidget);
    });
  });

  testWidgets('turning it off asks first', (tester) async {
    final server = FakeAddress(addressReady());
    await _on(tester, server, (tour) async {
      await tour.tap('Turn off');
      expect(server.chosen, isEmpty);
      expect(find.text('Turn off the secure address?'), findsOneWidget);
      server.state = addressOff;
      await tour.tap('Turn off');
      expect(server.chosen.single['reach'], isNull);
      expect(find.text('Make a secure address'), findsOneWidget);
    });
  });

  testWidgets('after turning it off the page leads to Tailscale’s list', (
    tester,
  ) async {
    for (final (before, stays) in [
      (addressReady(), true),
      (addressTrouble('tailscale_sign_in_ended'), true),
      (addressTrouble('tailscale_removed'), false),
    ]) {
      final server = FakeAddress(before);
      await _on(tester, server, (tour) async {
        expect(find.text('Open Tailscale’s list'), findsNothing);
        await tour.tap('Turn off');
        server.state = addressOff;
        await tour.tap('Turn off');
        expect(
          find.text('Open Tailscale’s list'),
          stays ? findsOneWidget : findsNothing,
        );
        expect(
          find.textContaining('list of machines as expired'),
          stays ? findsOneWidget : findsNothing,
        );
        if (_pictures == null || !stays) return;
        await tour.loadPictures();
        await tour.photograph('$_pictures/left-in-the-list.png');
      });
    }
  });

  testWidgets('a sign-in that was stopped leaves nothing to tidy', (
    tester,
  ) async {
    final server = FakeAddress(addressSignIn);
    await _on(tester, server, (tour) async {
      server.state = addressOff;
      await tour.tap('Stop');
      expect(find.text('Make a secure address'), findsOneWidget);
      expect(find.text('Open Tailscale’s list'), findsNothing);
    });
  });

  testWidgets('a server without the part does not mention it', (tester) async {
    final able = FakeAddress(addressOff);
    await _on(tester, able, (tour) async {
      expect(find.text('Secure address'), findsOneWidget);
    }, path: ['admin']);
    final unable = FakeAddress({...addressOff, 'available': false});
    await _on(tester, unable, (tour) async {
      expect(find.text('Backups'), findsOneWidget);
      expect(find.text('Secure address'), findsNothing);
    }, path: ['admin']);
  });

  testWidgets('Your server warns before the sign-in ends and when it fails', (
    tester,
  ) async {
    for (final (kind, name, title) in [
      ('sign_in_ends', '9', 'The Tailscale sign-in ends in 9 days'),
      ('sign_in_ends', '1', 'The Tailscale sign-in ends in a day'),
      ('sign_in_ends', '0', 'The Tailscale sign-in ends within a day'),
      (
        'address_trouble',
        'tailscale_unreachable',
        'Your server can’t be reached away from home',
      ),
    ]) {
      final server = FakeAddress(addressReady());
      await _on(
        tester,
        server,
        (tour) async {
          expect(find.text(title), findsOneWidget);
          await tour.tap('See the address');
          expect(find.text(breakable(samplePlace)), findsOneWidget);
        },
        path: ['admin'],
        more: {'admin/alerts': _alerts(kind, name)},
      );
    }
  });

  for (final page in addressPages) {
    for (final look in _looks) {
      testWidgets('${page.name}, ${look.name}', (tester) async {
        await PhoneTour.run(
          tester,
          (tour) async {
            await page.open(tour);
            expect(tester.takeException(), isNull);
            if (_pictures == null) return;
            await tour.loadPictures();
            final name = page.name.toLowerCase().replaceAll(' ', '-');
            await tour.photograph('$_pictures/$name-${look.name}.png');
          },
          screen: const Size(402, 874),
          appearance: look.appearance,
          textScale: look.scale,
          replies: page.replies,
        );
      });
    }
  }
}
