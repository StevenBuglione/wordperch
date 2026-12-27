import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/front/couch/poster.dart';
import 'package:wordperch_playground/ui/couch/lane.dart';
import 'package:wordperch_playground/ui/couch/standing.dart';

import 'support/couch.dart';

const _facts = '2019 · 9 hours';
const _around = 24.0;

void main() {
  Future<Couch> open(WidgetTester tester) => Couch.page(
    tester,
    Align(
      alignment: Alignment.topLeft,
      child: CouchShelf(
        memory: 'row',
        first: true,
        count: 12,
        width: 200,
        height: 300,
        name: (i) => 'Book $i',
        open: (_) {},
        cell: (_, _) => const PosterFrame(
          width: 200,
          says: _facts,
          child: SizedBox.expand(),
        ),
      ),
    ),
  );

  Future<void> halfway(WidgetTester tester) async {
    await tester.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await tester.pump();
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 80));
  }

  Iterable<Matrix4> turned(WidgetTester tester) => tester
      .widgetList<Transform>(find.byType(Transform))
      .map((one) => one.transform)
      .where((place) => place.entry(3, 2) != 0);

  testWidgets('the facts come and go without a layer of their own', (
    tester,
  ) async {
    await open(tester);
    expect(find.text(_facts), findsOneWidget);
    await halfway(tester);
    expect(find.text(_facts), findsNWidgets(2));
    expect(
      find.descendant(
        of: find.byType(PosterFrame),
        matching: find.byWidgetPredicate(
          (one) =>
              one is AnimatedOpacity || one is Opacity || one is FadeTransition,
        ),
      ),
      findsNothing,
    );
    for (final line in tester.widgetList<Text>(find.text(_facts))) {
      expect(line.style!.color!.a, inExclusiveRange(0, 1));
    }
  });

  testWidgets('the cover leans and its shadow stays flat', (tester) async {
    final couch = await open(tester);
    await halfway(tester);
    expect(turned(tester), isNotEmpty);
    expect(
      find.descendant(
        of: find.byWidgetPredicate(
          (one) => one is Transform && one.transform.entry(3, 2) != 0,
        ),
        matching: find.byWidgetPredicate(
          (one) =>
              one is CustomPaint && '${one.painter}'.contains('ShadePainter'),
        ),
      ),
      findsNothing,
    );
    await couch.settle(120);
    expect(turned(tester), isEmpty);
    expect(couch.focused, 'Book 1');
    expect(find.text(_facts), findsOneWidget);
  });

  for (final width in [160.0, 224.0, 260.0]) {
    testWidgets('the facts are readable on a white poster $width wide', (
      tester,
    ) async {
      final shot = GlobalKey();
      await Couch.page(
        tester,
        Align(
          alignment: Alignment.topLeft,
          child: Standing(
            true,
            child: RepaintBoundary(
              key: shot,
              child: Padding(
                padding: const EdgeInsets.all(_around),
                child: PosterFrame(
                  width: width,
                  says: _facts,
                  child: const ColoredBox(color: Color(0xffffffff)),
                ),
              ),
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      final frame = shot.currentContext!.findRenderObject()!;
      final box = frame as RenderRepaintBoundary;
      final seen = tester.getRect(find.text(_facts));
      final line = Rect.fromPoints(
        box.globalToLocal(seen.topLeft),
        box.globalToLocal(seen.bottomRight),
      );
      final top = line.top;
      final beside = line.left.round() - 5;
      final light = (await tester.runAsync(() async {
        final image = await box.toImage();
        final bytes = (await image.toByteData())!;
        final column = [
          for (var y = 0; y < image.height; y++)
            bytes.getUint8((y * image.width + beside) * 4),
        ];
        image.dispose();
        return column;
      }))!;
      int at(double y) => light[y.round()];
      expect(at(top), lessThan(26));
      expect(at(top + line.height / 2), lessThan(26));
      expect(at(top + line.height - 2), lessThan(26));
      expect(at(top - line.height / 2), lessThan(90));
      expect(at(_around + width * .75), greaterThan(240));
    });
  }
}
