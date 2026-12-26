import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/picked_tools.dart';

void main() {
  const page = Size(1440, 900), tools = Size(280, 50);

  Rect placed(Rect words) =>
      OverWords(words).getPositionForChild(page, tools) & tools;

  test('the tools stand over the words that were picked', () {
    final over = placed(const Rect.fromLTRB(200, 400, 500, 430));
    expect(over.center.dx, 350);
    expect(over.bottom, lessThan(400));
  });

  test('the tools go under words at the top and stay on the page', () {
    expect(placed(const Rect.fromLTRB(200, 40, 500, 60)).top, greaterThan(60));
    expect(placed(const Rect.fromLTRB(0, 400, 10, 400)).left, 12);
    expect(
      placed(const Rect.fromLTRB(1430, 20, 1440, 890)).bottom,
      lessThanOrEqualTo(888),
    );
  });
}
