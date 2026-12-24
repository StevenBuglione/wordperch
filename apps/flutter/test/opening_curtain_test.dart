import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/page_opening.dart';
import 'package:wordperch_playground/reader/opening_curtain.dart';
import 'package:wordperch_playground/reader/page_arrival.dart';
import 'package:wordperch_playground/reader/perch/director.dart';
import 'package:wordperch_playground/reader/perch/shapes.dart';
import 'package:wordperch_playground/reader/warm_up.dart';

class _Page implements PageOpening {
  final steps = <String>[];
  int finished = 0;

  @override
  double clock = 2;

  @override
  bool tries(String step) => true;

  @override
  void warmed(String step, int milliseconds) => steps.add(step);

  @override
  Future<void> finish() async => finished++;
}

Widget _blank(BuildContext context, double along) => const Text('sample');

Widget _broken(BuildContext context, double along) =>
    throw StateError('no such thing');

Widget _host(_Page page, List<WarmStep> steps, Widget child) => Directionality(
  textDirection: TextDirection.ltr,
  child: OpeningCurtain(page, handOver: () {}, steps: steps, child: child),
);

void main() {
  testWidgets('the opening ends once the page is there, and never twice', (
    tester,
  ) async {
    final page = _Page();
    await tester.pumpWidget(
      _host(page, const [WarmStep('one', _blank)], const SizedBox()),
    );
    await tester.pump(const Duration(milliseconds: 100));
    await tester.pump(const Duration(milliseconds: 100));
    expect(page.steps, ['one']);
    expect(page.finished, 0, reason: 'the page is still on its way');
    await tester.pumpWidget(
      _host(page, const [
        WarmStep('one', _blank),
      ], const Arrived(child: Text('Home'))),
    );
    await tester.pump();
    await tester.pump();
    expect(page.finished, 1);
    expect(find.text('sample'), findsNothing);
    await tester.pump(const Duration(seconds: 5));
    expect(page.finished, 1);
  });

  testWidgets('a step that fails or hangs is skipped', (tester) async {
    final page = _Page();
    await tester.pumpWidget(
      _host(page, [
        const WarmStep('broken', _broken),
        WarmStep(
          'endless',
          _blank,
          prepare: () => Future<void>.delayed(const Duration(minutes: 1)),
        ),
        const WarmStep('last', _blank),
      ], const Arrived(child: Text('Home'))),
    );
    for (var i = 0; i < 10; i++) {
      await tester.pump(const Duration(milliseconds: 60));
    }
    expect(page.steps, ['broken', 'endless', 'last']);
    expect(page.finished, 1);
    await tester.pump(const Duration(minutes: 1));
  });

  testWidgets('a page that never comes does not keep the opening', (
    tester,
  ) async {
    final page = _Page();
    await tester.pumpWidget(_host(page, const [], const SizedBox()));
    await tester.pump(const Duration(seconds: 1));
    expect(page.finished, 0);
    for (var i = 0; i < 10; i++) {
      await tester.pump(const Duration(milliseconds: 300));
    }
    expect(page.finished, 1);
  });

  test('the sign-in page carries on from the opening that just played', () {
    final director = PerchDirector(() => null)
      ..meet(() => 3.1)
      ..enter(still: false);
    addTearDown(director.dispose);
    expect(director.clock, openingEnd, reason: 'its own opening stays away');
    expect(director.busy, isFalse, reason: 'nothing moves under the opening');
    expect(director.finished, isFalse, reason: 'the words are still to come');
    final before = director.words;
    director.takeOver();
    expect(director.words, closeTo(before, 1e-9));
    for (var i = 0; i < 60; i++) {
      director.advance(.04);
    }
    expect(director.finished, isTrue);
    expect(director.clock, greaterThan(openingEnd));
  });

  test('touching the form brings the words at once and leaves the bird', () {
    final director = PerchDirector(() => null)
      ..meet(() => 4.2)
      ..enter(still: false)
      ..takeOver();
    addTearDown(director.dispose);
    final clock = director.clock;
    director.finish();
    expect(director.finished, isTrue);
    expect(director.clock, clock);
  });
}
