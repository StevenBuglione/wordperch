import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/ai_account.dart';
import 'package:wordperch_playground/reader/intelligence/accounts.dart';
import 'package:wordperch_playground/reader/intelligence/connect_here.dart';
import 'package:wordperch_playground/ui/scan_code.dart';

import 'support/phone_tour.dart';
import 'support/reader_claude.dart';

typedef _Screen = ({Size size, bool web, bool tv, bool phone});

const _phone = (size: Size(402, 874), web: false, tv: false, phone: true);
const _tv = (size: Size(1920, 1080), web: false, tv: true, phone: false);
const Map<String, _Screen> _screens = {
  'a phone': _phone,
  'a tablet': (size: Size(1024, 1366), web: false, tv: false, phone: false),
  'the web on a phone': (
    size: Size(402, 874),
    web: true,
    tv: false,
    phone: true,
  ),
  'the web on a computer': (
    size: Size(1440, 900),
    web: true,
    tv: false,
    phone: false,
  ),
};

Future<void> _on(
  WidgetTester tester,
  _Screen screen,
  ReaderClaude claude,
  Future<void> Function(PhoneTour tour) body,
) => PhoneTour.run(
  tester,
  screen: screen.size,
  browser: screen.web,
  tv: screen.tv,
  state: 'standard',
  replies: claude.replies,
  (tour) async {
    claude.watchPages(tester);
    await body(tour);
    await tester.binding.handlePopRoute();
    await tour.settle();
  },
);

String _shown(PhoneTour tour) => tour.labels.join('\n');

Future<void> _showCode(PhoneTour tour, _Screen screen) async {
  await tour.prefer(IntelligenceAccounts(tour.session));
  await tour.tap('Claude');
  await tour.tap(screen.tv ? 'Scan to sign in' : 'Use another device');
  expect(find.byType(ScanCode), findsOneWidget);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final MapEntry(key: name, value: screen) in _screens.entries) {
    testWidgets('Claude is signed in to and out of on $name', (tester) async {
      final claude = ReaderClaude();
      await _on(tester, screen, claude, (tour) async {
        await tour.prefer(IntelligenceAccounts(tour.session));
        await tour.tap('Claude');
        await tour.tap('Connect');
        expect(find.byType(ScanCode), findsNothing);
        await tour.tap('Sign in to claude.ai');
        expect(claude.pages, [claudePage]);

        final entry = tester.widget<TextField>(find.byType(TextField).last);
        expect(entry.obscureText, isTrue);
        expect(entry.autofillHints, isNull);
        await tester.enterText(find.byType(TextField).last, claudeCode);
        await tour.settle(4);
        await tester.testTextInput.receiveAction(TextInputAction.done);
        await tour.settle(24);
        expect(claude.codes, [claudeCode], reason: 'the code is sent once');
        expect(claude.connected, isTrue);
        expect(tour.labels, contains('Connected'));
        expect(_shown(tour), isNot(contains(claudeCode)));

        await tour.tap('Sign out');
        expect(claude.connected, isTrue, reason: 'it asks first');
        expect(_shown(tour), contains('on all your devices?'));
        await tour.tap('Sign out');
        expect(claude.asked.last, 'DELETE me/ai/claude');
        expect(tour.labels, contains('Not connected'));
        expect(_shown(tour), contains('You can do that at claude.ai.'));
      });
    });

    testWidgets('a wrong code connects nothing on $name', (tester) async {
      final claude = ReaderClaude();
      await _on(tester, screen, claude, (tour) async {
        await tour.prefer(IntelligenceAccounts(tour.session));
        await tour.tap('Claude');
        await tour.tap('Connect');
        await tour.tap('Sign in to claude.ai');
        await tester.enterText(find.byType(TextField).last, 'synthetic-wrong');
        await tour.settle(4);
        await tester.testTextInput.receiveAction(TextInputAction.done);
        await tour.settle();
        expect(claude.codes, ['synthetic-wrong']);
        expect(claude.connected, isFalse);
        expect(tour.labels, contains('Try again'));
      });
    });

    testWidgets('a scanned code names the reader and Claude first on $name', (
      tester,
    ) async {
      final claude = ReaderClaude();
      await _on(tester, screen, claude, (tour) async {
        final link = SignInLink('claude', ReaderClaude.reference);
        final session = tour.session;
        await tour.prefer(IntelligenceAccounts(session, link: link));
        expect(claude.asked, isEmpty, reason: 'nothing starts by itself');
        final reader = session.reader.name;
        final question = tour.labels.singleWhere(
          (line) => line.contains(' as $reader') && line.contains('claude.ai'),
        );
        expect(question, contains('Claude'));

        claude.refusal = 'claude_handoff_other_reader';
        await tour.tap('Continue');
        expect(claude.asked, ['POST me/ai/claude/handoff/redeem']);
        expect(_shown(tour), contains('That QR code is for someone else.'));
        expect(claude.connected, isFalse);
      });
    });
  }

  for (final MapEntry(key: name, value: screen) in {
    ..._screens,
    'a TV': _tv,
  }.entries) {
    for (final (state, words) in [
      ('connected', 'Connected'),
      ('cancelled', 'The sign-in was cancelled. Nothing was saved.'),
      ('expired', 'expired'),
    ]) {
      testWidgets('the scan code on $name ends as $state', (tester) async {
        final claude = ReaderClaude();
        await _on(tester, screen, claude, (tour) async {
          await _showCode(tour, screen);
          await tour.settle(30);
          expect(find.byType(ScanCode), findsOneWidget);
          claude
            ..handed = state
            ..connected = state == 'connected';
          await tour.settle(28);
          expect(find.byType(ScanCode), findsNothing);
          expect(_shown(tour), contains(words));
          if (state == 'connected') return;
          claude.handed = 'waiting';
          await tour.tap('Try again');
          expect(claude.connected, isFalse);
        });
      });
    }
  }

  testWidgets('a TV shows only the scan code and takes no code itself', (
    tester,
  ) async {
    final claude = ReaderClaude();
    await _on(tester, _tv, claude, (tour) async {
      await _showCode(tour, _tv);
      expect(find.byType(TextField), findsNothing);
      expect(claude.asked, ['POST me/ai/claude/handoff']);
      expect(claude.pages, isEmpty);
    });
  });

  testWidgets('an older server still says when the account is connected', (
    tester,
  ) async {
    final claude = ReaderClaude(tellsProgress: false);
    await _on(tester, _tv, claude, (tour) async {
      await _showCode(tour, _tv);
      await tour.settle(30);
      expect(find.byType(ScanCode), findsOneWidget);
      claude.connected = true;
      await tour.settle(28);
      expect(find.byType(ScanCode), findsNothing);
      expect(tour.labels, contains('Connected'));
    });
  });

  testWidgets('chat offers the scan code too', (tester) async {
    final claude = ReaderClaude();
    await _on(tester, _phone, claude, (tour) async {
      tour.start(connectAnAccount(tour.context, tour.session));
      await tour.settle();
      await tour.tap('Claude');
      await tour.tap('Use another device');
      expect(find.byType(ScanCode), findsOneWidget);
    });
  });
}
