import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/studio/catch_up/home.dart';
import 'package:wordperch_playground/studio/catch_up/novel.dart';
import 'package:wordperch_playground/ui/catch_up/leaf.dart';
import 'package:wordperch_playground/ui/cover_colors.dart';
import 'package:wordperch_playground/ui/story/look.dart';

Future<void> show(WidgetTester tester, Widget child) async {
  tester.view
    ..devicePixelRatio = 1
    ..physicalSize = const Size(402, 874);
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    MaterialApp(
      home: ToneScope(
        Tones.phoneDark,
        child: Scaffold(body: Center(child: child)),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  for (final place in ['Six weeks ago', 'Talk me back in']) {
    testWidgets('holding Home’s card at “$place” offers to try first', (
      tester,
    ) async {
      final ran = <String>[];
      await show(
        tester,
        ReturnCard(
          'You stopped in Chapter 23',
          ago: 'Six weeks ago',
          fill: Colors.brown,
          open: () => ran.add('open'),
          talk: () => ran.add('talk'),
          tryFirst: () => ran.add('try'),
        ),
      );
      expect(find.text('Let me try first'), findsNothing);
      await tester.longPress(find.text(place));
      await tester.pumpAndSettle();
      expect(ran, isEmpty);
      await tester.tap(find.text('Let me try first'));
      await tester.pumpAndSettle();
      expect(ran, ['try']);
    });
  }

  testWidgets('Test me waits inside How you got here', (tester) async {
    var asked = 0;
    await show(
      tester,
      StoryLook(
        colors: const CoverColors(
          HSLColor.fromAHSL(1, 40, .3, .3),
          HSLColor.fromAHSL(1, 40, .5, .5),
        ),
        tones: Tones.phoneDark,
        child: CatchUpLeaf(
          novelReturn.story,
          go: (_) {},
          talk: () {},
          test: () => asked++,
        ),
      ),
    );
    expect(find.text('Test me'), findsNothing);
    await tester.ensureVisible(find.text('How you got here'));
    await tester.tap(find.text('How you got here'));
    await tester.pumpAndSettle();
    await tester.ensureVisible(find.text('Test me'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Test me'));
    expect(asked, 1);
  });
}
