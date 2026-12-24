import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/studio/server/facts.dart';
import 'package:wordperch_playground/studio/server/letter.dart';
import 'package:wordperch_playground/studio/server/proposal.dart';
import 'package:wordperch_playground/studio/server/scene.dart';
import 'package:wordperch_playground/ui/adaptive.dart';

import 'support/phone_tour.dart';

Widget _phone(Widget page, {double scale = 1, bool still = false}) {
  const edges = EdgeInsets.only(top: 59, bottom: 34);
  return MediaQuery(
    data: MediaQueryData(
      size: const Size(402, 874),
      padding: edges,
      viewPadding: edges,
      disableAnimations: still,
      textScaler: TextScaler.linear(scale),
    ),
    child: DisplayScope(false, phoneScreen: true, child: page),
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  void size(WidgetTester tester) {
    tester.view
      ..physicalSize = const Size(402, 874)
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
  }

  for (final take in ['a', 'b']) {
    for (final moment in HomeFacts.all.keys) {
      testWidgets('$take fits at $moment in both looks and text sizes', (
        tester,
      ) async {
        size(tester);
        for (final paper in [false, true]) {
          for (final scale in [1.0, 2.0]) {
            await tester.pumpWidget(
              _phone(
                ServerProposal(take, moment: moment, paper: paper),
                scale: scale,
                still: true,
              ),
            );
            await tester.pump(const Duration(milliseconds: 100));
            expect(tester.takeException(), isNull);
          }
        }
      });
    }
  }

  testWidgets('the page rests after it has opened', (tester) async {
    size(tester);
    await tester.pumpWidget(_phone(const ServerProposal('visit')));
    for (var i = 0; i < 300; i++) {
      await tester.pump(const Duration(milliseconds: 33));
    }
    expect(tester.binding.hasScheduledFrame, isFalse);
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('tapping the letter opens it and Not now puts it back', (
    tester,
  ) async {
    size(tester);
    await tester.pumpWidget(
      _phone(const ServerProposal('visit', moment: 'update'), still: true),
    );
    await tester.tapAt(HomeScene.letterAt(402).center);
    await tester.pump();
    await tester.pump(const Duration(seconds: 1));
    expect(find.byType(LetterPage), findsOneWidget);
    await tester.tap(
      find.descendant(
        of: find.byType(LetterPage),
        matching: find.text('Not now'),
      ),
    );
    await tester.pump(const Duration(seconds: 1));
    expect(find.byType(LetterPage), findsNothing);
  });

  testWidgets('a screen reader hears how the server is', (tester) async {
    size(tester);
    final semantics = tester.ensureSemantics();
    for (final take in ['a', 'b']) {
      await tester.pumpWidget(
        _phone(ServerProposal(take, moment: 'trouble'), still: true),
      );
      await tester.pump(const Duration(milliseconds: 100));
      final heard = <String>[];
      void visit(SemanticsNode node) {
        heard.add(node.label);
        node.visitChildren((child) {
          visit(child);
          return true;
        });
      }

      visit(tester.binding.renderViews.first.debugSemantics!);
      expect(heard.join('|'), contains('The last backup didn’t finish'));
      expect(heard.join('|'), contains('People, 5 people, 1 invited'));
    }
    semantics.dispose();
  });
}
