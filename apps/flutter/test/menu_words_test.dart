import 'dart:async';
import 'dart:typed_data';

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';
import 'package:wordperch_playground/ui/growing_menu.dart';

import 'support/phone_tour.dart';

const _frame = Duration(milliseconds: 8);
const _screen = Size(402, 874);
const _outside = Offset(40, 700);
const _words = Color(0xffff0000);

Future<int> _seen(WidgetTester tester) async {
  final layer = tester.binding.renderViews.single.debugLayer! as OffsetLayer;
  final pixels = await tester.runAsync(() async {
    final image = await layer.toImage(Offset.zero & _screen);
    final bytes = await image.toByteData();
    image.dispose();
    return bytes!.buffer.asUint8List();
  });
  return _red(pixels!);
}

int _red(Uint8List pixels) {
  var red = 0;
  for (var at = 0; at < pixels.length; at += 4) {
    if (pixels[at] > pixels[at + 1] + 40 && pixels[at] > pixels[at + 2] + 40) {
      red++;
    }
  }
  return red;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> open(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) look, {
    required Widget child,
  }) => PhoneTour.run(tester, screen: _screen, (tour) async {
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 400)),
    );
    final button = find.bySemanticsLabel('Account').hitTestable().first;
    unawaited(
      showGlassPopover<void>(
        tester.element(button),
        dismiss: 'Close',
        origin: AlignmentDirectional.topEnd,
        width: 250,
        builder: (_) => child,
      ),
    );
    await tester.pump();
    await look(tour);
  });

  Widget rows(double tall) => SizedBox(
    height: tall,
    child: const ColoredBox(color: _words),
  );

  Future<List<int>> frames(WidgetTester tester, int count) async => [
    for (var i = 0; i < count; i++)
      await () async {
        await tester.pump(_frame);
        return _seen(tester);
      }(),
  ];

  testWidgets('words are there in every frame of an opening and a closing', (
    tester,
  ) async {
    await open(tester, child: rows(300), (tour) async {
      final opening = await frames(tester, 62);
      final whole = opening.last;
      expect(whole, greaterThan(50000));
      for (var i = 25; i < opening.length; i++) {
        expect(opening[i], greaterThan(whole * .9), reason: 'frame $i opening');
      }
      await tester.tapAt(_outside);
      await tester.pump();
      expect(await _seen(tester), greaterThan(whole * .98));
      final closing = await frames(tester, 14);
      var before = whole;
      for (final (i, now) in closing.indexed) {
        expect(now, lessThan(before * 1.05), reason: 'frame $i jumps back');
        if (i < 5) expect(now, greaterThan(whole * .3), reason: 'frame $i');
        before = now;
      }
      await tour.settle();
      expect(find.byType(GrowingMenu), findsNothing);
    });
  });

  for (final (name, first) in [
    ('taller', const SizedBox(height: 40)),
    ('as tall', const SizedBox(height: 300)),
  ]) {
    testWidgets('rows that come while the menu opens show at once, $name', (
      tester,
    ) async {
      final answer = Completer<void>();
      await open(
        tester,
        child: FutureBuilder(
          future: answer.future,
          builder: (_, reply) =>
              reply.connectionState == ConnectionState.done ? rows(300) : first,
        ),
        (tour) async {
          final waiting = await frames(tester, 26);
          expect(waiting.last, lessThan(5000));
          answer.complete();
          await tester.pump(_frame);
          final late = await frames(tester, 30);
          expect(late.last, greaterThan(50000));
          for (final (i, now) in late.indexed) {
            expect(now, greaterThan(late.last * .9), reason: 'frame $i');
          }
          await tour.settle();
        },
      );
    });
  }

  testWidgets('a menu that stands still in its content is copied once', (
    tester,
  ) async {
    await open(tester, child: rows(300), (tour) async {
      final sheet = tester
          .widget<SnapshotWidget>(
            find.descendant(
              of: find.byType(GrowingMenu),
              matching: find.byType(SnapshotWidget),
            ),
          )
          .controller;
      await frames(tester, 6);
      var told = 0;
      sheet.addListener(() => told++);
      await frames(tester, 30);
      expect(told, 0);
      await tour.settle();
    });
  });
}
