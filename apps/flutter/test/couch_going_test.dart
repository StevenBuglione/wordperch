import 'package:flutter/rendering.dart' show OpacityLayer;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/front/couch/going.dart';

void main() {
  testWidgets('each part goes with the scroll, without one layer for all', (
    tester,
  ) async {
    final scroll = ScrollController();
    addTearDown(scroll.dispose);
    var built = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: ListView(
          controller: scroll,
          children: [
            GoesWithScroll(
              child: SizedBox(
                height: 900,
                child: Column(
                  children: [
                    for (final name in ['Cover', 'Words'])
                      GoingPart(
                        child: Builder(
                          builder: (_) {
                            built++;
                            return Text(name);
                          },
                        ),
                      ),
                  ],
                ),
              ),
            ),
            const SizedBox(height: 3000),
          ],
        ),
      ),
    );
    double shown(String name) => tester
        .widget<FadeTransition>(
          find
              .ancestor(
                of: find.text(name, skipOffstage: false),
                matching: find.byType(FadeTransition, skipOffstage: false),
              )
              .first,
        )
        .opacity
        .value;
    int faded() => tester.layers
        .whereType<OpacityLayer>()
        .where((layer) => layer.alpha! > 0 && layer.alpha! < 255)
        .length;

    final before = built;
    for (final (pixels, left) in [(0.0, 1.0), (260.0, 1.0), (470.0, .5)]) {
      scroll.jumpTo(pixels);
      await tester.pump();
      expect((shown('Cover'), shown('Words')), (left, left), reason: '$pixels');
    }
    expect(built, before);
    expect(faded(), 2);
    scroll.jumpTo(680);
    await tester.pump();
    expect((shown('Cover'), faded()), (0, 0));
  });

  testWidgets('a part on a page that keeps it still is left alone', (
    tester,
  ) async {
    await tester.pumpWidget(
      const MaterialApp(home: GoingPart(child: Text('Words'))),
    );
    expect(
      find.ancestor(
        of: find.text('Words'),
        matching: find.byWidgetPredicate(
          (widget) => widget is FadeTransition && widget.child is Text,
        ),
      ),
      findsNothing,
    );
  });
}
