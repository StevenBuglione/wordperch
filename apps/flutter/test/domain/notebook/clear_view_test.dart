import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook/clear_view.dart';

void main() {
  double rest(
    double offset, {
    double most = 2000,
    List<double> tops = const [],
    ({double top, double bottom})? show,
  }) => restingOffset(
    offset: offset,
    most: most,
    clearTop: 100,
    clearBottom: 600,
    tops: tops,
    show: show,
  );

  test('a page that already shows the line doesn’t move', () {
    expect(rest(37, show: (top: 200, bottom: 300), tops: [150]), 37);
  });

  test('a line below is lifted clear of the words, under a whole line', () {
    final to = rest(
      0,
      show: (top: 900, bottom: 1000),
      tops: [380, 460, 520, 900],
    );
    expect(to, 520 - 100);
    expect(1000 - to, lessThanOrEqualTo(600));
  });

  test('a line above comes down clear of the buttons', () {
    final to = rest(900, show: (top: 500, bottom: 560), tops: [420, 500]);
    expect(500 - to, greaterThanOrEqualTo(100));
  });

  test('a line taller than the room starts right below the buttons', () {
    expect(rest(0, show: (top: 700, bottom: 1500), tops: [650, 700]), 600);
  });

  test('a page that got shorter rests with a whole line at the top', () {
    expect(rest(950, most: 800, tops: [700, 820, 960]), 720);
  });

  test('a page that got short enough goes back to its title', () {
    expect(rest(500, most: 0, tops: [160]), 0);
  });

  test('a line counts as showing only when all of it is in the clear', () {
    Sight at(double top, double bottom) =>
        sightOf(top: top, bottom: bottom, clearTop: 60, clearBottom: 700);
    expect(at(60, 90), Sight.showing);
    expect(at(670, 700), Sight.showing);
    expect(at(40, 70), Sight.above);
    expect(at(690, 720), Sight.below, reason: 'behind the spoken words');
    expect(at(60, 900), Sight.showing, reason: 'taller than the screen');
    expect(at(300, 1100), Sight.below, reason: 'only its start is showing');
  });
}
