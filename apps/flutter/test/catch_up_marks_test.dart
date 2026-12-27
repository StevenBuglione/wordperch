import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/catch_up.dart';

void main() {
  const last = BookLine(
    'The tide had turned. The boat knew it.',
    7,
    href: 'g',
    start: 100,
    end: 138,
  );

  BookLine mark(String words, int start, {String href = 'g'}) =>
      BookLine(words, 7, href: href, start: start, end: start + words.length);

  void shows(BookLine line, {required bool once}) {
    final page = CatchUp(lastLines: last, marked: [line]);
    expect(page.lastMarks, once ? [line] : isEmpty);
    expect(page.otherMarks, once ? isEmpty : [line]);
  }

  test('a highlight of the last lines is shown on them and not again', () {
    shows(last, once: true);
    shows(mark('The tide had\n turned.', 100), once: true);
    shows(
      mark('Nobody spoke. The tide had turned. The boat knew it.', 86),
      once: true,
    );
  });

  test('any other highlight keeps its own place', () {
    shows(mark('Nobody spoke.', 80), once: false);
    shows(mark('The tide had turned.', 900), once: false);
    shows(mark('The tide had turned.', 100, href: 'h'), once: false);
  });

  test('without last lines every highlight is shown', () {
    const page = CatchUp(marked: [last]);
    expect(page.lastMarks, isEmpty);
    expect(page.otherMarks, [last]);
  });
}
