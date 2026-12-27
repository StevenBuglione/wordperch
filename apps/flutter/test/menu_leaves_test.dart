import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/adding/details.dart';
import 'package:wordperch_playground/reader/collections/membership.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/inbox.dart';
import 'package:wordperch_playground/reader/loan_actions.dart';
import 'package:wordperch_playground/ui/cover_lift.dart';
import 'package:wordperch_playground/ui/cover_menu.dart';
import 'package:wordperch_playground/ui/growing_menu.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _loans = {
  'enabled': true,
  'lent': <Object>[],
  'candidates': [
    {'id': 'kim', 'name': 'Kim'},
  ],
};

List<int?> _spoken(WidgetTester tester) {
  final nodes = <int?>[];
  tester.binding.defaultBinaryMessenger.setMockDecodedMessageHandler<Object?>(
    SystemChannels.accessibility,
    (message) async {
      if (message case {'type': 'focus', 'nodeId': final int node}) {
        nodes.add(node);
      }
      return null;
    },
  );
  addTearDown(
    () => tester.binding.defaultBinaryMessenger
        .setMockDecodedMessageHandler<Object?>(
          SystemChannels.accessibility,
          null,
        ),
  );
  return nodes;
}

AnimationStatus? _menu(WidgetTester tester) =>
    switch (find.byType(GrowingMenu).evaluate().firstOrNull) {
      final menu? => (menu.widget as GrowingMenu).animation.status,
      null => null,
    };

Future<void> _leaves(WidgetTester tester, String row, Type page) async {
  expect(_menu(tester), AnimationStatus.completed);
  await tester.tap(find.text(row).last);
  await tester.pump();
  expect(find.byType(page, skipOffstage: false), findsOneWidget);
  expect(_menu(tester), AnimationStatus.reverse);
  await tester.pump(const Duration(milliseconds: 16));
  expect(find.byType(page), findsOneWidget);
  expect(_menu(tester), AnimationStatus.reverse);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (row, page) in [
    ('Book details', BookDetailsPage),
    ('Lend', LoanSheet),
    ('Report a book issue', FeedbackPage),
    ('Add to collection', Membership),
  ]) {
    testWidgets('the menu closes while "$row" opens', (tester) async {
      final semantics = tester.ensureSemantics();
      final spoken = _spoken(tester);
      await PhoneTour.run(
        tester,
        (tour) async {
          await tour.visit(['book', 'test']);
          await tour.tap('Book actions');
          if (row == 'Add to collection') await tour.tap('Add');
          await _leaves(tester, row, page);
          await tour.settle();
          expect(find.byType(GrowingMenu), findsNothing);
          expect(spoken, isEmpty);
          await tester.binding.handlePopRoute();
          await tour.settle();
          expect(find.byType(page), findsNothing);
          expect(find.byType(GrowingMenu), findsNothing);
          expect(spoken, [
            tester.getSemantics(find.bySemanticsLabel('Book actions')).id,
          ]);
        },
        screen: _phone,
        replies: {'GET books/test/loans': _loans},
      );
      semantics.dispose();
    });
  }

  testWidgets('Start over asks over the plain page', (tester) async {
    await PhoneTour.run(tester, (tour) async {
      await tour.visit(['book', 'test']);
      await tour.tap('Book actions');
      await tester.tap(find.text('Start over').last);
      await tester.pump();
      expect(_menu(tester), AnimationStatus.reverse);
      await tour.settle();
      expect(find.byType(GrowingMenu), findsNothing);
      await tour.tap('Cancel');
      expect(find.byType(GrowingMenu), findsNothing);
    }, screen: _phone);
  });

  testWidgets('the menu of a held cover closes while a page opens', (
    tester,
  ) async {
    final semantics = tester.ensureSemantics();
    final spoken = _spoken(tester);
    await PhoneTour.run(tester, (tour) async {
      final cover = find.byType(CoverPress).first;
      await tester.ensureVisible(cover);
      await tour.settle(2);
      final name = tester.widget<CoverPress>(cover).name;
      final finger = await tester.startGesture(tester.getCenter(cover));
      await tester.pump(LiftLook.wait + const Duration(milliseconds: 40));
      await finger.up();
      await tour.settle();
      expect(find.byType(CoverMenu), findsOneWidget);
      await tour.tap('Add');
      await _leaves(tester, 'Add to collection', Membership);
      await tour.settle();
      expect(find.byType(CoverMenu), findsNothing);
      await tester.binding.handlePopRoute();
      await tour.settle();
      expect(find.byType(CoverMenu), findsNothing);
      expect(spoken, [
        tester
            .getSemantics(
              find.descendant(of: cover, matching: find.bySemanticsLabel(name)),
            )
            .id,
      ]);
    }, screen: _phone);
    semantics.dispose();
  });
}
