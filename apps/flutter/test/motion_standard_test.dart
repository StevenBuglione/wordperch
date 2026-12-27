import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/book_route.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/resume_strip.dart';

import 'support/page_measure.dart';
import 'support/phone_tour.dart';

abstract final class MotionLimit {
  static const answers = 2;
  static const light = .05;
  static const arriving = .08;
  static const change = .08;
  static const leap = .2;
  static const backward = .5;
  static const start = .2;
  static const settled = Duration(milliseconds: 560);
  static const moved = .5;
}

const _frame = Duration(milliseconds: 16);
const _title = 'The River Gate';
const _phone = Size(402, 874), _pad = Size(834, 1194), _wide = Size(1440, 900);

bool _shows(Widget it) => switch (it) {
  BookCover(:final book) => book.title == _title,
  SeatedCover(:final book) => book.title == _title,
  _ => false,
};

final _flying = find.byElementPredicate(
  (it) => _shows(it.widget) && ModalRoute.of(it) == null,
);

final _tile = find
    .byElementPredicate(
      (it) =>
          _shows(it.widget) &&
          placeOf(it)!.height > 100 &&
          ModalRoute.of(it) is! BookRoute,
    )
    .hitTestable();

final _covers = find.byElementPredicate(
  (it) => _shows(it.widget) && ModalRoute.of(it) is BookRoute,
);

Rect _page(WidgetTester tester) => [
  for (final cover in _covers.evaluate()) placeOf(cover)!,
].reduce((a, b) => a.height > b.height ? a : b);

double _light(Uint8List bytes) {
  var sum = 0.0;
  var count = 0;
  for (var i = 0; i < bytes.length; i += 4 * 7) {
    sum += .2126 * bytes[i] + .7152 * bytes[i + 1] + .0722 * bytes[i + 2];
    count++;
  }
  return sum / count / 255;
}

bool _differs(Uint8List a, Uint8List b) {
  for (var i = 0; i < a.length; i += 4) {
    if ((a[i] - b[i]).abs() > 3) return true;
  }
  return false;
}

class _Film {
  _Film(this.tour);
  final PhoneTour tour;
  final lights = <double>[];
  final flight = <Rect>[];
  int answered = 0, copies = 0;

  Future<void> play(Future<void> Function() begin, {int frames = 40}) async {
    final before = (await tour.pixels()).bytes;
    lights.add(_light(before));
    await begin();
    for (var i = 1; i <= frames; i++) {
      await tour.tester.pump(_frame);
      final covers = _flying.evaluate().length;
      copies = math.max(copies, covers);
      if (covers > 0) flight.add(tour.tester.getRect(_flying.first));
      final now = (await tour.pixels()).bytes;
      if (answered == 0 && _differs(before, now)) answered = i;
      lights.add(_light(now));
    }
  }

  void answersAtOnce(String why) => expect(
    answered,
    inInclusiveRange(1, MotionLimit.answers),
    reason: '$why shows nothing in its first frames',
  );

  void neverFlashes(String why, {double limit = MotionLimit.light}) {
    final low = math.min(lights.first, lights.last);
    final high = math.max(lights.first, lights.last);
    expect(
      low - lights.reduce(math.min),
      lessThan(limit),
      reason: '$why goes dark: $lights',
    );
    expect(
      lights.reduce(math.max) - high,
      lessThan(limit),
      reason: '$why goes bright: $lights',
    );
    for (var i = 1; i < lights.length; i++) {
      expect(
        (lights[i] - lights[i - 1]).abs(),
        lessThan(MotionLimit.change),
        reason: '$why jumps in frame $i: $lights',
      );
    }
  }

  void travels(String why, {required Rect from, required Rect to}) {
    expect(copies, 1, reason: '$why draws the cover more than once');
    final way = to.center - from.center;
    final far = math.max(1, way.distance);
    final grows = (to.height - from.height).abs();
    final all = [from, ...flight, to];
    for (var i = 1; i < all.length; i++) {
      final step = all[i].center - all[i - 1].center;
      final along = (step.dx * way.dx + step.dy * way.dy) / far;
      expect(
        along,
        greaterThan(-MotionLimit.backward),
        reason: '$why turns back in frame $i: $all',
      );
      expect(
        (all[i].height - all[i - 1].height).abs() / math.max(1, grows),
        lessThan(MotionLimit.leap),
        reason: '$why leaps in frame $i: $all',
      );
      expect(
        (all[i].height - from.height) * (to.height - from.height).sign,
        inInclusiveRange(-MotionLimit.backward, grows + MotionLimit.backward),
        reason: '$why overshoots in frame $i: $all',
      );
    }
  }
}

Map<String, Object> _slow() => {
  '*': (http.BaseRequest request) async {
    if (request.url.path.contains('cover')) {
      await Future<void>.delayed(const Duration(seconds: 3));
    }
    return null;
  },
};

Future<Rect> _find(PhoneTour tour, String from, {bool pictures = true}) async {
  await tour.visit([from]);
  await tour.settle(6);
  if (pictures) await tour.loadPictures();
  await Scrollable.ensureVisible(
    tour.tester.element(_tile.first),
    alignment: .4,
  );
  await tour.settle(3);
  return tour.tester.getRect(_tile.first);
}

Map<String, Rect> _words(WidgetTester tester) {
  final all = <String, Rect>{};
  for (final (i, element)
      in find
          .descendant(
            of: find.byElementPredicate(
              (it) => it.widget is Scaffold && ModalRoute.of(it) is BookRoute,
            ),
            matching: find.byType(Text),
          )
          .evaluate()
          .indexed) {
    final place = placeOf(element);
    if (place != null) all['$i ${(element.widget as Text).data}'] = place;
  }
  return all;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (window, from) in const [
    (_phone, 'home'),
    (_pad, 'home'),
    (_pad, 'library'),
    (_wide, 'home'),
    (_wide, 'library'),
  ]) {
    for (final (appearance, art) in const [
      ('DARK', 'ready'),
      ('PAPER', 'ready'),
      ('PAPER', 'slow'),
      ('PAPER', 'missing'),
    ]) {
      testWidgets('a cover goes from $from to its page and back in one move '
          'at $window in $appearance, $art', (tester) async {
        await PhoneTour.run(
          tester,
          screen: window,
          appearance: appearance,
          state: art == 'missing' ? 'missing' : 'owner',
          replies: art == 'slow' ? _slow() : const {},
          (tour) async {
            final tile = await _find(tour, from, pictures: art != 'slow');
            final cover = _tile.first;
            final out = _Film(tour);
            await out.play(() => tester.tap(cover));
            final there = _page(tester);
            out
              ..answersAtOnce('Opening')
              ..neverFlashes(
                'Opening',
                limit: art == 'slow' ? MotionLimit.arriving : MotionLimit.light,
              )
              ..travels('Opening', from: tile, to: there);
            await tour.settle();
            final home = _Film(tour);
            await home.play(tester.binding.handlePopRoute);
            home
              ..answersAtOnce('Going back')
              ..neverFlashes('Going back')
              ..travels('Going back', from: there, to: tile);
            expect(_covers, findsNothing);
            expect(tester.getRect(_tile.first), tile);
          },
        );
      });
    }
  }

  for (final (window, from) in const [
    (_phone, 'home'),
    (_pad, 'library'),
    (_wide, 'library'),
  ]) {
    group('at $window', () {
      testWidgets('the bar stays where it is while the page grows and '
          'shrinks', (tester) async {
        await PhoneTour.run(tester, screen: window, (tour) async {
          await _find(tour, from);
          final flight = <Rect>[];
          Future<void> watch() async {
            for (var i = 0; i < 30; i++) {
              await tester.pump(_frame);
              for (final it in find.byType(ResumeStrip).evaluate()) {
                if (ModalRoute.of(it) is BookRoute) flight.add(placeOf(it)!);
              }
            }
          }

          await tester.tap(_tile.first);
          await watch();
          final rests = flight.last;
          expect(flight.length, greaterThan(20));
          await tour.settle();
          await tester.binding.handlePopRoute();
          await watch();
          for (final bar in flight) {
            expect(
              (bar.topLeft - rests.topLeft).distance +
                  (bar.bottomRight - rests.bottomRight).distance,
              lessThan(MotionLimit.moved),
              reason: '$flight',
            );
          }
        });
      });

      testWidgets('nothing moves once the page has arrived, however late its '
          'pictures are', (tester) async {
        await PhoneTour.run(tester, screen: window, replies: _slow(), (
          tour,
        ) async {
          await _find(tour, from, pictures: false);
          await tester.tap(_tile.first);
          await tester.pump();
          await tester.pump(MotionLimit.settled);
          await tester.pump(_frame);
          final before = _words(tester);
          final cover = _page(tester);
          expect(before, isNotEmpty);
          await tour.settle(40);
          await tour.loadPictures();
          final after = _words(tester);
          expect(after.keys, before.keys);
          for (final MapEntry(key: word, value: place) in before.entries) {
            expect(
              (after[word]!.topLeft - place.topLeft).distance,
              lessThan(MotionLimit.moved),
              reason: word,
            );
          }
          expect(_page(tester), cover);
        });
      });

      for (final wait in const [0, 40]) {
        testWidgets('two taps $wait ms apart open the book once', (
          tester,
        ) async {
          await PhoneTour.run(tester, screen: window, (tour) async {
            final tile = await _find(tour, from);
            await tester.tapAt(tile.center);
            if (wait > 0) await tester.pump(Duration(milliseconds: wait));
            await tester.tapAt(tile.center);
            await tour.settle();
            expect(_covers, findsWidgets);
            await tester.binding.handlePopRoute();
            await tour.settle();
            expect(_covers, findsNothing);
            expect(tester.getRect(_tile.first), tile);
          });
        });
      }

      for (final milliseconds in const [48, 160, 280]) {
        testWidgets('Back after $milliseconds ms turns the cover round where '
            'it is', (tester) async {
          await PhoneTour.run(tester, screen: window, (tour) async {
            final tile = await _find(tour, from);
            await tester.tap(_tile.first);
            for (var at = 0; at < milliseconds; at += 16) {
              await tester.pump(_frame);
            }
            final held = tester.getRect(_flying.first);
            final home = _Film(tour);
            await home.play(tester.binding.handlePopRoute);
            home
              ..neverFlashes('Turning round')
              ..travels('Turning round', from: held, to: tile);
            await tour.settle();
            expect(_covers, findsNothing);
            expect(tester.getRect(_tile.first), tile);
          });
        });
      }

      testWidgets('with reduced motion the page is there in the first frame', (
        tester,
      ) async {
        tester.platformDispatcher.accessibilityFeaturesTestValue =
            const FakeAccessibilityFeatures(disableAnimations: true);
        addTearDown(
          tester.platformDispatcher.clearAccessibilityFeaturesTestValue,
        );
        await PhoneTour.run(tester, screen: window, (tour) async {
          final tile = await _find(tour, from);
          final out = _Film(tour);
          await out.play(() => tester.tap(_tile.first), frames: 12);
          expect(out.flight, isEmpty);
          expect(out.answered, inInclusiveRange(1, MotionLimit.answers));
          final there = _page(tester);
          await tour.settle();
          expect(_page(tester), there);
          final home = _Film(tour);
          await home.play(tester.binding.handlePopRoute, frames: 12);
          expect(home.flight, isEmpty);
          expect(tester.getRect(_tile.first), tile);
        });
      });

      for (final appearance in const ['DARK', 'PAPER']) {
        testWidgets('the reader opens and closes without a flash in '
            '$appearance', (tester) async {
          await PhoneTour.run(tester, screen: window, appearance: appearance, (
            tour,
          ) async {
            await _find(tour, from);
            await tester.tap(_tile.first);
            await tour.settle();
            final read = find
                .byWidgetPredicate(
                  (it) => it is Text && (it.data ?? '').startsWith('Resume'),
                )
                .hitTestable();
            final enter = _Film(tour);
            await enter.play(() => tester.tap(read.first), frames: 60);
            expect(find.byType(ReadingPage), findsOneWidget);
            enter
              ..answersAtOnce('Opening the reader')
              ..neverFlashes('Opening the reader');
            await tour.settle();
            final leave = _Film(tour);
            await leave.play(tester.binding.handlePopRoute, frames: 60);
            expect(find.byType(ReadingPage), findsNothing);
            leave
              ..answersAtOnce('Leaving the reader')
              ..neverFlashes('Leaving the reader');
          });
        });
      }
    });
  }

  testWidgets('the keyboard finds its place again after Back halfway', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: _wide, (tour) async {
      await _find(tour, 'library');
      final press = tester.element(_tile.first);
      for (var i = 0; i < 40; i++) {
        await tester.sendKeyEvent(LogicalKeyboardKey.tab);
        await tester.pump();
        final now = FocusManager.instance.primaryFocus?.context;
        final here = now?.findAncestorWidgetOfExactType<CoverPress>();
        if (here?.book.title == _title) break;
      }
      final focus = FocusManager.instance.primaryFocus;
      expect(
        focus?.context?.findAncestorWidgetOfExactType<CoverPress>()?.book.title,
        _title,
      );
      final bounds = placeOf(focus!.context! as Element)!;
      expect((Offset.zero & _wide).contains(bounds.topLeft), isTrue);
      expect((Offset.zero & _wide).contains(bounds.bottomRight), isTrue);
      await tester.sendKeyEvent(LogicalKeyboardKey.enter);
      for (var i = 0; i < 8; i++) {
        await tester.pump(_frame);
      }
      expect(_flying, findsOneWidget);
      await tester.binding.handlePopRoute();
      await tour.settle();
      expect(FocusManager.instance.primaryFocus, focus);
      expect(press.mounted, isTrue);
    });
  });
}
