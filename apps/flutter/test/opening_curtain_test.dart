import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/page_opening.dart';
import 'package:wordperch_playground/reader/opening_curtain.dart';
import 'package:wordperch_playground/reader/page_arrival.dart';
import 'package:wordperch_playground/reader/perch/director.dart';
import 'package:wordperch_playground/reader/perch/shapes.dart';
import 'package:wordperch_playground/reader/quiet_warm_up.dart';
import 'package:wordperch_playground/reader/warm_up.dart';

class _Page implements PageOpening {
  final steps = <String>[];
  final whole = <bool>[];
  final left = Completer<void>();

  @override
  double clock = 2;

  @override
  Future<void> get gone => left.future;

  @override
  bool plain = false;

  @override
  void warmed(String step, int milliseconds) => steps.add(step);

  @override
  Future<void> finish({required bool whole}) async {
    this.whole.add(whole);
    left.complete();
  }
}

Future<bool> _done() async => true;

Future<bool> _broken() async => throw StateError('no such thing');

Widget _curtain(_Page page, Widget child, {bool signIn = false}) =>
    Directionality(
      textDirection: TextDirection.ltr,
      child: OpeningCurtain(
        page,
        carriesOn: () => signIn,
        handOver: () {},
        child: child,
      ),
    );

Widget _warming(_Page? page, List<WarmStep> steps, {bool library = true}) =>
    Directionality(
      textDirection: TextDirection.ltr,
      child: QuietWarmUp(
        page,
        steps: steps,
        child: Arrived(library: library, child: const Text('Home')),
      ),
    );

Future<void> _pass(WidgetTester tester, int milliseconds) async {
  for (var spent = 0; spent < milliseconds; spent += 50) {
    await tester.pump(const Duration(milliseconds: 50));
  }
}

void main() {
  testWidgets('the opening ends the moment the page is there, once', (
    tester,
  ) async {
    final page = _Page();
    await tester.pumpWidget(_curtain(page, const SizedBox()));
    await _pass(tester, 500);
    expect(page.whole, isEmpty, reason: 'the page is still on its way');
    await tester.pumpWidget(_curtain(page, const Arrived(child: Text('Home'))));
    await tester.pump();
    expect(page.whole, [false]);
    await _pass(tester, 5000);
    expect(page.whole, [false]);
  });

  testWidgets('the sign-in page waits for the scene to come to its end', (
    tester,
  ) async {
    final page = _Page();
    await tester.pumpWidget(
      _curtain(page, const Arrived(child: Text('Sign in')), signIn: true),
    );
    await tester.pump();
    expect(page.whole, [true]);
  });

  testWidgets('a page that never comes does not keep the opening', (
    tester,
  ) async {
    final page = _Page();
    await tester.pumpWidget(_curtain(page, const SizedBox()));
    await _pass(tester, 1900);
    expect(page.whole, isEmpty);
    await _pass(tester, 300);
    expect(page.whole, [false]);
  });

  testWidgets('warm-up waits for a quiet moment after the opening', (
    tester,
  ) async {
    final page = _Page();
    await tester.pumpWidget(
      _warming(page, const [WarmStep('one', _done), WarmStep('two', _done)]),
    );
    await _pass(tester, 3000);
    expect(page.steps, isEmpty, reason: 'the opening is still there');
    page.left.complete();
    await _pass(tester, 700);
    expect(page.steps, isEmpty);
    await _pass(tester, 150);
    expect(page.steps, ['one'], reason: 'one step at a time');
    await _pass(tester, 500);
    expect(page.steps, ['one', 'two']);
  });

  testWidgets('a touch stops warm-up and it goes on after a rest', (
    tester,
  ) async {
    final page = _Page()..left.complete();
    var runs = 0;
    await tester.pumpWidget(
      _warming(page, [WarmStep('long', () async => ++runs == 1000)]),
    );
    await _pass(tester, 1500);
    expect(runs, greaterThan(2));
    await tester.tap(find.text('Home'));
    final before = runs;
    await _pass(tester, 2800);
    expect(runs, before);
    await _pass(tester, 700);
    expect(runs, greaterThan(before));
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('a step that fails or hangs is skipped', (tester) async {
    final page = _Page()..left.complete();
    await tester.pumpWidget(
      _warming(page, [
        const WarmStep('broken', _broken),
        WarmStep(
          'endless',
          () => Future.delayed(const Duration(minutes: 1), () => true),
        ),
        const WarmStep('last', _done),
      ]),
    );
    await _pass(tester, 2500);
    expect(page.steps, ['broken', 'endless', 'last']);
    expect(find.text('Home'), findsOneWidget);
    await tester.pump(const Duration(minutes: 1));
  });

  testWidgets('a step done in pieces goes on until nothing is left', (
    tester,
  ) async {
    final page = _Page()..left.complete();
    var left = 4;
    await tester.pumpWidget(
      _warming(page, [WarmStep('pieces', () async => --left == 0)]),
    );
    await _pass(tester, 850);
    expect(left, 3, reason: 'one piece at a time');
    await _pass(tester, 1500);
    expect(left, 0);
    expect(page.steps, hasLength(4));
  });

  testWidgets('work asked for later starts again from its beginning', (
    tester,
  ) async {
    final page = _Page();
    await tester.pumpWidget(_warming(page, const [WarmStep('one', _done)]));
    final quiet = QuietWarmUp.of(tester.element(find.text('Home')))!;
    var left = 2, begun = 0;
    WarmStep pages() {
      begun++;
      left = 2;
      return WarmStep('pages', () async => --left == 0);
    }

    quiet.ask(pages());
    await _pass(tester, 1500);
    expect(page.steps, isEmpty, reason: 'the opening is still there');
    page.left.complete();
    await _pass(tester, 2000);
    expect(page.steps, ['pages', 'pages', 'one']);
    quiet.ask(pages());
    await _pass(tester, 850);
    expect(left, 1);
    quiet.ask(pages());
    await _pass(tester, 700);
    expect(left, 2, reason: 'it waits for a quiet moment again');
    await _pass(tester, 700);
    expect((left, begun), (0, 3));
    expect(page.steps.last, 'pages');
    await _pass(tester, 3000);
    expect(page.steps, hasLength(6), reason: 'nothing is left to do');
  });

  testWidgets('an app without an opening does only what a page asks for', (
    tester,
  ) async {
    final done = <String>[];
    WarmStep step(String name) => WarmStep(name, () async {
      done.add(name);
      return true;
    });
    await tester.pumpWidget(_warming(null, [step('menu')]));
    QuietWarmUp.of(tester.element(find.text('Home')))!.ask(step('pages'));
    await _pass(tester, 700);
    expect(done, isEmpty);
    await _pass(tester, 2000);
    expect(done, ['pages']);
  });

  testWidgets('nothing is warmed without the graphics chip', (tester) async {
    final page = _Page()
      ..plain = true
      ..left.complete();
    await tester.pumpWidget(_warming(page, const [WarmStep('one', _done)]));
    await _pass(tester, 3000);
    expect(page.steps, isEmpty);
  });

  testWidgets('nothing is warmed before the library is there', (tester) async {
    final page = _Page()..left.complete();
    await tester.pumpWidget(
      _warming(page, const [WarmStep('one', _done)], library: false),
    );
    await _pass(tester, 5000);
    expect(page.steps, isEmpty);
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
