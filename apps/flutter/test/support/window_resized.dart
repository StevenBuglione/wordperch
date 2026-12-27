import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialPageRoute;

import 'heard_order.dart';
import 'phone_pages.dart';
import 'phone_tour.dart';
import 'steady_binding.dart';

const _wide = Size(1440, 900), _narrow = Size(560, 900);

const _tabs = ['home', 'library', 'chats', 'notebook', 'search'];

Future<void> _resize(PhoneTour tour, Size window) async {
  tour.tester.view.physicalSize = window;
  await tour.settle(4);
  expect(tour.tester.takeException(), isNull, reason: 'At $window');
}

Future<void> _thereAndBack(PhoneTour tour) async {
  await _resize(tour, _narrow);
  await _resize(tour, _wide);
}

const windowResizedParts = 6;

void checkWindowResized(int part) {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  for (final (at, page) in phonePages.indexed) {
    if (at % windowResizedParts != part - 1) continue;
    testWidgets('${page.name} is kept when the window changes size', (
      tester,
    ) async {
      final handle = tester.ensureSemantics();
      await PhoneTour.run(
        tester,
        (tour) async {
          await page.open(tour);
          await _thereAndBack(tour);
          final nav = tester.state<NavigatorState>(
            find.byType(Navigator).first,
          );
          unawaited(
            nav.push(
              MaterialPageRoute<void>(
                builder: (_) => const Center(child: Text('On top')),
              ),
            ),
          );
          await tour.settle(20);
          await _thereAndBack(tour);
          await _resize(tour, _narrow);
          nav.pop();
          await tour.settle(20);
          expect(tester.takeException(), isNull);
          if (!inAnotherOrder.containsKey(page.name)) {
            expect(heardOutOfOrder(tester, page.name, complete: false), isNull);
          }
        },
        screen: _narrow,
        state: page.state,
        signedOut: page.signedOut,
        welcomed: page.welcomed,
        path: page.path,
        layout: page.layout,
        replies: page.replies,
        music: page.sampleMusic,
      );
      handle.dispose();
    });
  }

  if (part != 1) return;
  testWidgets('a tab you left is kept when the window changes size', (
    tester,
  ) async {
    final handle = tester.ensureSemantics();
    await PhoneTour.run(tester, screen: _wide, (tour) async {
      for (final tab in _tabs) {
        await tour.visit([tab]);
        await tour.settle(20);
      }
      await _thereAndBack(tour);
      for (final tab in _tabs) {
        await tour.visit([tab]);
        await _thereAndBack(tour);
      }
    });
    handle.dispose();
  });
}
