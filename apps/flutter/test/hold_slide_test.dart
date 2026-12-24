import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/hold_slide.dart';
import 'package:wordperch_playground/ui/press.dart';

void main() {
  late List<String> picked;
  late List<Object?> felt;

  Future<TestGesture> hold(WidgetTester tester, {bool rows = true}) async {
    picked = [];
    felt = [];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method.startsWith('Haptic')) felt.add(call.arguments);
        return null;
      },
    );
    await tester.pumpWidget(
      MaterialApp(
        home: Builder(
          builder: (context) => Align(
            alignment: Alignment.bottomCenter,
            child: Press(
              'More',
              () => picked.add('tap'),
              const SizedBox.square(dimension: 48),
              onLongPress: () => showDialog<void>(
                context: context,
                builder: (context) => Center(
                  child: SlideArea(
                    child: ColoredBox(
                      color: Colors.grey,
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          for (final name in ['One', 'Two'])
                            if (rows)
                              SlideRow(
                                run: () {
                                  picked.add(name);
                                  Navigator.pop(context);
                                },
                                builder: (_, {required under}) => SizedBox(
                                  width: 200,
                                  height: 48,
                                  child: Text(under ? '$name held' : name),
                                ),
                              ),
                          const SizedBox(width: 200, height: 48),
                        ],
                      ),
                    ),
                  ),
                ),
              ).ignore(),
            ),
          ),
        ),
      ),
    );
    final finger = await tester.startGesture(
      tester.getCenter(find.byType(Press)),
    );
    await tester.pump(const Duration(milliseconds: 520));
    await tester.pump(const Duration(milliseconds: 400));
    expect(find.byType(SlideArea), findsOneWidget);
    return finger;
  }

  testWidgets('one touch holds, slides over the rows and picks one', (
    tester,
  ) async {
    final finger = await hold(tester);
    await finger.moveTo(tester.getCenter(find.text('Two')));
    await tester.pump();
    expect(find.text('Two held'), findsOneWidget);
    await finger.moveTo(tester.getCenter(find.text('One')));
    await tester.pump();
    expect(find.text('Two held'), findsNothing);
    expect(find.text('One held'), findsOneWidget);
    await finger.up();
    await tester.pumpAndSettle();
    expect(picked, ['One']);
    expect(find.byType(SlideArea), findsNothing);
    expect(felt, everyElement('HapticFeedbackType.selectionClick'));
    expect(felt, isNotEmpty);
  });

  for (final (way, crosses) in [('over a row', true), ('straight', false)]) {
    testWidgets('letting go outside, $way, leaves it open until a tap', (
      tester,
    ) async {
      final finger = await hold(tester);
      if (crosses) {
        await finger.moveTo(tester.getCenter(find.text('Two')));
        await tester.pump();
        expect(find.text('Two held'), findsOneWidget);
      }
      await finger.moveTo(const Offset(10, 10));
      await finger.up();
      await tester.pumpAndSettle();
      expect(picked, isEmpty);
      expect(find.text('Two held'), findsNothing);
      expect(find.byType(SlideArea), findsOneWidget);
      await tester.tapAt(const Offset(10, 10));
      await tester.pumpAndSettle();
      expect(picked, isEmpty);
      expect(find.byType(SlideArea), findsNothing);
    });
  }

  testWidgets('letting go where nothing can be picked leaves it open', (
    tester,
  ) async {
    final finger = await hold(tester);
    final area = tester.getRect(find.byType(SlideArea));
    await finger.moveTo(area.bottomCenter.translate(0, -20));
    await finger.up();
    await tester.pumpAndSettle();
    expect(picked, isEmpty);
    expect(find.byType(SlideArea), findsOneWidget);
  });

  testWidgets('letting go without sliding leaves it open', (tester) async {
    final finger = await hold(tester);
    await finger.up();
    await tester.pumpAndSettle();
    expect(picked, isEmpty);
    expect(find.byType(SlideArea), findsOneWidget);
  });

  testWidgets('letting go before any row is there picks nothing', (
    tester,
  ) async {
    final finger = await hold(tester, rows: false);
    await finger.moveTo(const Offset(10, 10));
    await finger.up();
    await tester.pumpAndSettle();
    expect(picked, isEmpty);
    expect(find.byType(SlideArea), findsOneWidget);
  });

  testWidgets('a call that takes the touch away picks nothing', (tester) async {
    final finger = await hold(tester);
    await finger.moveTo(tester.getCenter(find.text('Two')));
    await tester.pump();
    await finger.cancel();
    await tester.pumpAndSettle();
    expect(picked, isEmpty);
    expect(find.text('Two held'), findsNothing);
  });
}
