import 'dart:math';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/changes_elsewhere.dart';

class _Late extends Fake implements Random {
  @override
  double nextDouble() => .8;
}

void main() {
  late int read;
  late bool reading;
  late ChangesElsewhere elsewhere;

  void waits(String name, Future<void> Function(WidgetTester tester) body) =>
      testWidgets(name, (tester) async {
        read = 0;
        reading = false;
        ChangesElsewhere.stopwatch = tester.binding.clock.stopwatch;
        addTearDown(() => ChangesElsewhere.stopwatch = Stopwatch.new);
        elsewhere = ChangesElsewhere(
          () async => read++,
          reading: () => reading,
          random: _Late(),
        )..watch();
        await tester.pumpWidget(
          Directionality(
            textDirection: TextDirection.ltr,
            child: ListView(
              children: [
                for (var i = 0; i < 60; i++) const SizedBox(height: 60),
              ],
            ),
          ),
        );
        elsewhere.heard('boot-1-1');
        await tester.pump(const Duration(seconds: 30));
        expect(read, 0);
        await body(tester);
        elsewhere.close();
      });

  waits('several changes at once are read once, and soon', (tester) async {
    for (final mark in ['boot-2-1', 'boot-3-1', 'boot-4-2']) {
      elsewhere.heard(mark);
      await tester.pump(const Duration(milliseconds: 100));
    }
    expect(read, 0);
    await tester.pump(ChangesElsewhere.settles);
    expect(read, 1);
    await tester.pump(const Duration(minutes: 2));
    expect(read, 1);
  });

  waits('a change made here reads nothing again', (tester) async {
    elsewhere.heard('boot-2-1');
    await tester.pump(const Duration(milliseconds: 100));
    elsewhere.made('boot-2-');
    await tester.pump(const Duration(minutes: 1));
    expect(read, 0);
  });

  waits('nothing moves under a finger or in the middle of a page', (
    tester,
  ) async {
    final finger = await tester.startGesture(const Offset(200, 400));
    elsewhere.heard('boot-2-1');
    await tester.pump(const Duration(seconds: 5));
    expect(read, 0, reason: 'a finger is down');
    await finger.moveBy(const Offset(0, -300));
    await finger.up();
    await tester.pumpAndSettle();
    await tester.pump(const Duration(seconds: 20));
    expect(read, 0, reason: 'the page is scrolled');
    await tester.drag(find.byType(ListView), const Offset(0, 900));
    await tester.pumpAndSettle();
    await tester.pump(ChangesElsewhere.still * 2);
    expect(read, 1);
  });

  waits('a page out of sight holds nothing up', (tester) async {
    final page = tester.widget(find.byType(ListView));
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: TickerMode(enabled: false, child: page),
      ),
    );
    await tester.pump();
    tester.state<ScrollableState>(find.byType(Scrollable)).position.jumpTo(500);
    elsewhere.heard('boot-2-1');
    await tester.pump(const Duration(seconds: 2));
    expect(read, 1);
  });

  waits('an open book is never disturbed, and the news waits for its end', (
    tester,
  ) async {
    reading = true;
    elsewhere.heard('boot-2-1');
    await tester.pump(const Duration(minutes: 5));
    expect(read, 0);
    reading = false;
    elsewhere.stoppedReading();
    await tester.pump(const Duration(seconds: 1));
    expect(read, 1);
  });

  waits('places read elsewhere are looked at now and then', (tester) async {
    elsewhere.heard('boot-2-1');
    await tester.pump(const Duration(seconds: 1));
    expect(read, 1);
    for (var place = 2; place < 14; place++) {
      elsewhere.heard('boot-2-$place');
      await tester.pump(const Duration(seconds: 10));
    }
    expect(
      read,
      inInclusiveRange(5, 7),
      reason: 'twelve places in two minutes',
    );
  });

  waits('after a restart every page reads again once, not all together', (
    tester,
  ) async {
    elsewhere.heard('again-0-0');
    await tester.pump(const Duration(seconds: 4));
    expect(read, 0);
    await tester.pump(const Duration(seconds: 1));
    expect(read, 1);
    elsewhere.heard('again-0-0');
    await tester.pump(const Duration(minutes: 1));
    expect(read, 1);
  });

  waits('nothing is read while the app is away, and at once on return', (
    tester,
  ) async {
    elsewhere
      ..left()
      ..heard('boot-2-1');
    await tester.pump(const Duration(minutes: 1));
    expect(read, 0);
    await elsewhere.returned();
    expect(read, 1);
    await tester.pump(const Duration(minutes: 1));
    expect(read, 1);
  });

  waits('turning to another page reads what is waiting', (tester) async {
    elsewhere.turned();
    expect(read, 1, reason: 'the last look was half a minute ago');
    elsewhere.turned();
    await tester.pump();
    expect(read, 1);
    elsewhere
      ..heard('boot-2-1')
      ..turned();
    expect(read, 2);
  });
}
