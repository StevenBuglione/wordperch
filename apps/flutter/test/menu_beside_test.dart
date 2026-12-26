import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/menu_placement.dart';

const _phone = Size(402, 874);

Rect _menu(Rect word, double height, {bool beside = true}) {
  final placed = MenuPlacement(
    trigger: word,
    direction: Alignment.topLeft,
    insets: const EdgeInsets.fromLTRB(14, 62, 14, 34),
    width: 250,
    beside: beside,
  );
  final room = placed.getConstraintsForChild(BoxConstraints.tight(_phone));
  final size = room.constrain(Size(250, height));
  return placed.getPositionForChild(_phone, size) & size;
}

void main() {
  test('a menu opens under its word and leaves what is above in view', () {
    const word = Rect.fromLTWH(90, 460, 90, 30);
    final menu = _menu(word, 356);
    expect(menu.top, word.bottom + 8);
    expect(menu.left, word.left);
    expect(menu.bottom, lessThanOrEqualTo(_phone.height - 34));
    expect(_menu(word, 356, beside: false).bottom, word.top - 8);
  });

  test('a word near the end of the page has its menu above it', () {
    const word = Rect.fromLTWH(90, 700, 90, 30);
    expect(_menu(word, 356).bottom, word.top - 8);
    expect(_menu(word, 900).top, 62);
  });
}
