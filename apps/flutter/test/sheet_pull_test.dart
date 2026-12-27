import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/reader_sheet.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874), _side = Size(874, 402);

class _Sheet {
  _Sheet(this.tour);
  final PhoneTour tour;
  WidgetTester get tester => tour.tester;
  bool closed = false;
  final list = ScrollController();

  static const top = ValueKey('top of the sheet'), inside = ValueKey('rows');

  Future<void> open({
    int rows = 60,
    bool reversed = false,
    bool guarded = false,
    Widget? above,
  }) async {
    showReaderSheet<void>(
      context: tour.context,
      rounded: true,
      builder: (context) => PopScope(
        canPop: !guarded,
        child: SizedBox(
          height: MediaQuery.sizeOf(context).height * .8,
          child: Column(
            key: top,
            children: [
              const SizedBox(height: 90, child: SheetGrip()),
              ?above,
              Expanded(
                child: ListView(
                  key: inside,
                  controller: list,
                  reverse: reversed,
                  children: [
                    for (var i = 0; i < rows; i++)
                      SizedBox(height: 48, child: Text('Row $i')),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    ).then((_) => closed = true).ignore();
    await tour.settle();
  }

  double get y => tester.getTopLeft(find.byKey(top)).dy;
  Offset get middle => tester.getCenter(find.byKey(inside));

  Future<TestGesture> pull(double by, {int steps = 10}) async {
    final finger = await tester.startGesture(middle);
    await move(finger, by, steps: steps);
    return finger;
  }

  Future<void> move(TestGesture finger, double by, {int steps = 10}) async {
    for (var i = 0; i < steps; i++) {
      await finger.moveBy(
        Offset(0, by / steps),
        timeStamp: Duration(milliseconds: 40 * ++_moment),
      );
      await tester.pump(const Duration(milliseconds: 40));
    }
  }

  int _moment = 0;

  Future<void> lift(TestGesture finger) async {
    await finger.up(timeStamp: Duration(milliseconds: 40 * _moment + 400));
    await tour.settle();
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  void sheet(
    String name,
    Future<void> Function(_Sheet sheet) look, {
    Size screen = _phone,
    bool still = false,
  }) => testWidgets(name, (tester) async {
    if (still) {
      tester.platformDispatcher.accessibilityFeaturesTestValue =
          const FakeAccessibilityFeatures(disableAnimations: true);
      addTearDown(tester.platformDispatcher.clearAllTestValues);
    }
    await PhoneTour.run(tester, screen: screen, (tour) async {
      final sheet = _Sheet(tour);
      addTearDown(sheet.list.dispose);
      await look(sheet);
    });
  });

  for (final (screen, still) in const [
    (_phone, false),
    (_side, false),
    (_phone, true),
  ]) {
    final kind = '$screen${still ? ', with less motion' : ''}';

    sheet(
      'a pull at the top of a long list closes it, $kind',
      (sheet) async {
        await sheet.open();
        final stood = sheet.y;
        final finger = await sheet.pull(200);
        expect(sheet.y, greaterThan(stood + 120));
        expect(sheet.list.offset, 0);
        await sheet.lift(finger);
        expect(sheet.closed, isTrue);
      },
      screen: screen,
      still: still,
    );

    sheet(
      'a short pull lets it go back, $kind',
      (sheet) async {
        await sheet.open();
        final stood = sheet.y;
        await sheet.lift(await sheet.pull(60));
        expect(sheet.closed, isFalse);
        expect(sheet.y, stood);
      },
      screen: screen,
      still: still,
    );
  }

  sheet('a quick flick at the top closes it', (sheet) async {
    await sheet.open();
    await sheet.tester.flingFrom(sheet.middle, const Offset(0, 80), 1400);
    await sheet.tour.settle();
    expect(sheet.closed, isTrue);
  });

  sheet('a pull taken back keeps it and doesn\'t scroll', (sheet) async {
    await sheet.open();
    final stood = sheet.y;
    final finger = await sheet.pull(220);
    await sheet.move(finger, -190);
    expect(sheet.list.offset, 0);
    await sheet.lift(finger);
    expect(sheet.closed, isFalse);
    expect(sheet.y, stood);
  });

  sheet('a list that is scrolled only scrolls', (sheet) async {
    await sheet.open();
    sheet.list.jumpTo(100);
    await sheet.tour.settle(2);
    final stood = sheet.y;
    final finger = await sheet.pull(320);
    expect(sheet.list.offset, lessThanOrEqualTo(0));
    expect(sheet.y, stood);
    await sheet.lift(finger);
    expect(sheet.closed, isFalse);

    await sheet.lift(await sheet.pull(200));
    expect(sheet.closed, isTrue, reason: 'the next pull starts at the top');
  });

  sheet('a list read from its end is left alone', (sheet) async {
    await sheet.open(reversed: true);
    final stood = sheet.y;
    final finger = await sheet.pull(-160);
    expect(sheet.y, stood);
    await sheet.move(finger, 300);
    expect(sheet.y, stood);
    await sheet.lift(finger);
    expect(sheet.closed, isFalse);
  });

  sheet('a sheet that must stay goes back to its place', (sheet) async {
    await sheet.open(guarded: true);
    final stood = sheet.y;
    await sheet.lift(await sheet.pull(260));
    expect(sheet.closed, isFalse);
    expect(sheet.y, stood);
  });

  sheet('selecting words keeps it', (sheet) async {
    final words = TextEditingController(text: 'one two three ' * 12);
    addTearDown(words.dispose);
    await sheet.open(
      above: TextField(controller: words, minLines: 4, maxLines: 4),
    );
    final stood = sheet.y;
    final field = sheet.tester.getRect(find.byType(TextField));
    final finger = await sheet.tester.startGesture(
      field.topLeft + const Offset(60, 24),
    );
    await sheet.tester.pump(const Duration(milliseconds: 700));
    await sheet.move(finger, 60);
    expect(words.selection.isCollapsed, isFalse);
    expect(sheet.y, stood);
    await sheet.lift(finger);
    expect(sheet.closed, isFalse);
  });
}
