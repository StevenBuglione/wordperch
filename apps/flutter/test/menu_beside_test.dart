import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_menu.dart';
import 'package:wordperch_playground/ui/menu_placement.dart';

const _phone = Size(402, 874);

Rect _menu(Rect word, double height) {
  final placed = MenuPlacement(
    trigger: word,
    direction: Alignment.topLeft,
    insets: const EdgeInsets.fromLTRB(14, 62, 14, 34),
    width: 250,
    beside: true,
  );
  final room = placed.getConstraintsForChild(BoxConstraints.tight(_phone));
  final size = room.constrain(Size(250, height));
  return placed.getPositionForChild(_phone, size) & size;
}

void main() {
  test('a menu opens under its word and leaves what is above in view', () {
    const word = Rect.fromLTWH(90, 460, 90, 30);
    final menu = _menu(word, 340);
    expect(menu.top, word.bottom + 8);
    expect(menu.left, word.left);
    expect(menu.bottom, lessThanOrEqualTo(_phone.height - 34));
  });

  test('a menu that needs a little more room covers its word, no more', () {
    const word = Rect.fromLTWH(90, 480, 90, 34);
    expect(_menu(word, 340).top, 500);
    final longest = _menu(word, 600);
    expect((longest.top, longest.bottom), (word.top, 840));
  });

  test('a word near the end of the page has its menu above it', () {
    const word = Rect.fromLTWH(90, 700, 90, 30);
    expect(_menu(word, 356).bottom, word.top - 8);
    expect(_menu(word, 900).top, 62);
  });

  testWidgets('a long menu opens where its chosen row is', (tester) async {
    tester.view
      ..physicalSize = _phone
      ..devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      MaterialApp(
        home: Align(
          alignment: const Alignment(0, .1),
          child: Builder(
            builder: (word) => GestureDetector(
              onTap: () => showGlassMenu<int>(
                word,
                dismiss: 'Close',
                beside: true,
                origin: AlignmentDirectional.topStart,
                items: [
                  for (var i = 0; i < 14; i++)
                    GlassMenuItem(i, 'Row $i', null, checked: i == 13),
                ],
              ),
              child: const SizedBox(width: 90, height: 30, child: Text('word')),
            ),
          ),
        ),
      ),
    );
    await tester.tap(find.text('word'));
    await tester.pumpAndSettle();
    expect(find.text('Row 13').hitTestable(), findsOneWidget);
    expect(find.text('Row 0').hitTestable(), findsNothing);
  });
}
