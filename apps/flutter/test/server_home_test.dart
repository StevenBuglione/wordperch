import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/studio/server/facts.dart';
import 'package:wordperch_playground/studio/server/family.dart';
import 'package:wordperch_playground/studio/server/letter.dart';
import 'package:wordperch_playground/studio/server/proposal.dart';
import 'package:wordperch_playground/studio/server/scene.dart';
import 'package:wordperch_playground/studio/server/settings_list.dart';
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

  for (final take in [
    'a',
    'b',
    'c',
    'people',
    'backups',
    'updates',
    'plugins',
  ]) {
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

  for (final take in ['visit', 'visit-a']) {
    testWidgets('$take rests after it has opened', (tester) async {
      size(tester);
      await tester.pumpWidget(_phone(ServerProposal(take)));
      for (var i = 0; i < 300; i++) {
        await tester.pump(const Duration(milliseconds: 33));
      }
      expect(tester.binding.hasScheduledFrame, isFalse);
      await tester.pumpWidget(const SizedBox());
    });
  }

  for (final moment in HomeFacts.all.keys) {
    testWidgets('four rows show on the first screen at $moment', (
      tester,
    ) async {
      size(tester);
      await tester.pumpWidget(
        _phone(ServerProposal('c', moment: moment), still: true),
      );
      await tester.pump(const Duration(milliseconds: 100));
      final whole = tester
          .widgetList(find.byType(SettingsLine))
          .indexed
          .where(
            (line) =>
                tester.getBottomLeft(find.byType(SettingsLine).at(line.$1)).dy <
                874 - 34,
          );
      expect(whole.length, greaterThanOrEqualTo(4));
    });
  }

  testWidgets('a row opens its page and Back returns', (tester) async {
    size(tester);
    await tester.pumpWidget(_phone(const ServerProposal('c'), still: true));
    await tester.pump(const Duration(milliseconds: 100));
    await tester.tap(find.text('People'));
    await tester.pump();
    await tester.pump(const Duration(seconds: 1));
    expect(find.byType(PeoplePage), findsOneWidget);
    await tester.tap(find.bySemanticsLabel('Back').last);
    await tester.pump();
    await tester.pump(const Duration(seconds: 1));
    expect(find.byType(PeoplePage), findsNothing);
  });

  testWidgets('tapping the letter opens it and Not now puts it back', (
    tester,
  ) async {
    size(tester);
    await tester.pumpWidget(
      _phone(const ServerProposal('visit-a', moment: 'update'), still: true),
    );
    await tester.tapAt(SceneFit.page.letterAt(402).center);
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

  testWidgets('the letter in the header opens Updates', (tester) async {
    size(tester);
    await tester.pumpWidget(
      _phone(const ServerProposal('visit', moment: 'update'), still: true),
    );
    await tester.pump(const Duration(milliseconds: 100));
    await tester.tap(find.text('See what’s new'));
    await tester.pump();
    await tester.pump(const Duration(seconds: 1));
    expect(find.byType(UpdatesPage), findsOneWidget);
    expect(find.text('Update now'), findsOneWidget);
  });

  testWidgets('a screen reader hears how the server is', (tester) async {
    size(tester);
    final semantics = tester.ensureSemantics();
    for (final take in ['a', 'b', 'c']) {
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
      expect(
        heard.join('|'),
        contains(
          take == 'c'
              ? 'People\n5 people, 1 invited'
              : 'People, 5 people, 1 invited',
        ),
      );
    }
    semantics.dispose();
  });
}
