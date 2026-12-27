import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/motion.dart';

import '../tool/scrolls.dart';

void main() {
  for (final still in [true, false]) {
    testWidgets(
      still
          ? 'with motion off a list and a page are there at once'
          : 'with motion on a list and a page move there',
      (tester) async {
        final list = ScrollController();
        final pages = PageController();
        addTearDown(list.dispose);
        addTearDown(pages.dispose);
        late BuildContext here;
        await tester.pumpWidget(
          MaterialApp(
            home: MediaQuery(
              data: MediaQueryData(disableAnimations: still),
              child: Builder(
                builder: (context) {
                  here = context;
                  return Column(
                    children: [
                      Expanded(
                        child: ListView(
                          controller: list,
                          children: const [SizedBox(height: 3000)],
                        ),
                      ),
                      Expanded(
                        child: PageView(
                          controller: pages,
                          children: const [SizedBox(), SizedBox(), SizedBox()],
                        ),
                      ),
                    ],
                  );
                },
              ),
            ),
          ),
        );
        final time = motion(here, 300);
        unawaited(list.glide(400, time));
        unawaited(pages.glideToPage(2, time));
        expect(tester.takeException(), isNull);
        expect(list.offset, still ? 400 : 0);
        expect(pages.page, still ? 2 : 0);
        await tester.pumpAndSettle();
        expect(list.offset, 400);
        expect(pages.page, 2);
      },
    );
  }

  test('a screen cannot move a list on its own', () {
    const page = 'lib/reader/library.dart';
    for (final code in [
      'scroll.animateTo(0, duration: motion(context, 420), curve: curve);',
      'pages?.animateToPage(i, duration: motion(context, 420));',
      'pages.nextPage(duration: time, curve: curve);',
      'Scrollable.maybeOf(context)?.position.animateTo(0, duration: time);',
      'scroll\n    .animateTo(0, duration: time);',
    ]) {
      expect(violations(page, code), hasLength(1), reason: code);
    }
    for (final code in [
      'unawaited(scroll.glide(0, motion(context, 420)));',
      '''
late final rise = AnimationController(vsync: this);
void go() => rise.animateTo(1, duration: time);
''',
      '''
final AnimationController rise;
void go() => rise
    .animateTo(1, duration: time);
''',
      'here.nextPage();',
    ]) {
      expect(violations(page, code), isEmpty, reason: code);
    }
    const leaving = '''
final travel = controller;
if (travel.isAnimating) travel.animateBack(0, duration: time);
travel.animateTo(1, duration: time);
''';
    expect(violations(page, leaving), isEmpty);
    expect(violations(page, '$leaving\nscroll.animateTo(0, duration: time);'), [
      endsWith('scroll.animateTo('),
    ]);
    expect(
      violations('lib/ui/motion.dart', 'animateTo(to, duration: time)'),
      isEmpty,
    );
  });
}
