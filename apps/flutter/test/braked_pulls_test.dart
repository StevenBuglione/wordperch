import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/bar_lift.dart';
import 'package:wordperch_playground/reader/page_turner.dart';
import 'package:wordperch_playground/reader/player_pull.dart';
import 'package:wordperch_playground/reader/swiped_page.dart';
import 'package:wordperch_playground/ui/reader_sheet.dart';
import 'package:wordperch_playground/ui/swipe_row.dart';

import 'support/phone_tour.dart';

typedef Path = double Function(double ms);

const _brake = 64.0;
const _hertz = [60.0, 120.0];

Path _far(double far) =>
    (ms) => ms < 150 ? far * ms / 150 : far + far / 3900 * (ms - 150);

Path _back(double far) =>
    (ms) => ms < 200
    ? far * ms / 200
    : ms < 300
    ? far - far * .87 * (ms - 200) / 100
    : far * .13 - far / 3000 * (ms - 300);

Future<void> _draw(
  WidgetTester tester,
  Offset from,
  Offset way,
  Path at,
  double end,
  double hertz,
) async {
  final finger = await tester.startGesture(from);
  final step = Duration(microseconds: 1000000 ~/ hertz);
  var gone = 0.0;
  for (var time = step; time.inMicroseconds <= end * 1000; time += step) {
    final now = at(time.inMicroseconds / 1000);
    await finger.moveBy(way * (now - gone), timeStamp: time);
    gone = now;
    await tester.pump(step);
  }
  await finger.up(timeStamp: Duration(microseconds: (end * 1000).round()));
}

void _braked(
  String what,
  Future<void> Function(
    PhoneTour tour,
    Future<void> Function(Offset from, Offset way, double far) draw, {
    required bool back,
  })
  body,
) {
  for (final back in [false, true]) {
    for (final hertz in _hertz) {
      testWidgets(
        '$what ${back ? 'put back' : 'pulled far'}, '
        'braked at $hertz touches a second',
        (tester) => PhoneTour.run(
          screen: const Size(402, 874),
          tester,
          (tour) => body(
            tour,
            (from, way, far) => _draw(
              tester,
              from,
              way,
              back ? _back(far) : _far(far),
              (back ? 300 : 150) + _brake,
              hertz,
            ),
            back: back,
          ),
        ),
      );
    }
  }
}

const _down = Offset(0, 1), _up = Offset(0, -1);
const _right = Offset(1, 0), _left = Offset(-1, 0);

void main() {
  _braked('the player', (tour, draw, {required back}) async {
    var closed = false;
    Navigator.of(tour.context)
        .push(
          ReaderRoute<void>(
            settings: const RouteSettings(name: '/listening'),
            listening: true,
            reduced: false,
            mobile: true,
            builder: (context) => PlayerPull(
              minimize: () {
                closed = true;
                Navigator.pop(context);
              },
              child: const ColoredBox(color: Colors.black),
            ),
          ),
        )
        .ignore();
    await tour.settle();
    await draw(const Offset(200, 230), _down, 390);
    await tour.settle();
    expect(closed, !back);
  });

  _braked('a sheet', (tour, draw, {required back}) async {
    var closed = false;
    showReaderSheet<void>(
      context: tour.context,
      rounded: true,
      builder: (context) => const SizedBox(
        height: 700,
        child: Align(
          alignment: Alignment.topCenter,
          child: SizedBox(height: 90, child: SheetGrip()),
        ),
      ),
    ).then((_) => closed = true).ignore();
    await tour.settle();
    await draw(tour.tester.getCenter(find.byType(SheetGrip)), _down, 390);
    await tour.settle();
    expect(closed, !back);
  });

  for (final next in [true, false]) {
    _braked('the ${next ? 'next' : 'last'} page', (
      tour,
      draw, {
      required back,
    }) async {
      final turns = <bool>[];
      await tour.show(
        PageTurner(
          here: (id: 1, child: const ColoredBox(color: Colors.white)),
          beside: ({required next}) =>
              (id: next ? 2 : 0, child: const ColoredBox(color: Colors.grey)),
          more: ({required next}) => true,
          commit: ({required next, to}) async => turns.add(next),
          style: PageTurn.slide,
          paper: Colors.white,
          enabled: true,
        ),
      );
      await tour.settle();
      await draw(Offset(next ? 340 : 60, 400), next ? _left : _right, 260);
      await tour.settle();
      expect(turns, back ? isEmpty : [next]);
    });
  }

  _braked('the bar', (tour, draw, {required back}) async {
    var opened = false;
    await tour.show(
      Align(
        alignment: Alignment.bottomCenter,
        child: BarLift(
          expand: () => opened = true,
          child: const SizedBox(
            height: 60,
            width: 300,
            child: ColoredBox(color: Colors.black),
          ),
        ),
      ),
    );
    await tour.settle();
    await draw(tour.tester.getCenter(find.byType(BarLift)), _up, 300);
    await tour.settle();
    expect(opened, !back);
  });

  _braked('a page above', (tour, draw, {required back}) async {
    var left = false;
    Navigator.of(tour.context)
        .push(
          SwipedRoute<void>(
            still: false,
            builder: (_) => const ColoredBox(color: Colors.black),
          ),
        )
        .then((_) => left = true)
        .ignore();
    await tour.settle();
    await draw(const Offset(4, 400), _right, 300);
    await tour.settle();
    expect(left, !back);
  });

  _braked('a row', (tour, draw, {required back}) async {
    final opened = ValueNotifier<Object?>(null);
    addTearDown(opened.dispose);
    await tour.show(
      Center(
        child: SwipeRow(
          opened: opened,
          actions: [
            for (final label in ['Keep', 'Remove'])
              (
                label: label,
                icon: Icons.check,
                color: Colors.black,
                run: () {},
              ),
          ],
          child: const SizedBox(
            height: 60,
            width: double.infinity,
            child: ColoredBox(color: Colors.white, key: ValueKey('row')),
          ),
        ),
      ),
    );
    await tour.settle();
    final row = find.byKey(const ValueKey('row'));
    final stood = tour.tester.getTopLeft(row).dx;
    await draw(tour.tester.getCenter(row) + const Offset(120, 0), _left, 190);
    await tour.settle();
    expect(
      stood - tour.tester.getTopLeft(row).dx,
      back ? closeTo(0, 1) : greaterThan(80),
    );
  });
}
