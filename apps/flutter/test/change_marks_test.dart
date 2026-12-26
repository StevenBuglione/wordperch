import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/change_marks.dart';

void main() {
  test('the first mark is where this device begins', () {
    final marks = ChangeMarks();
    expect(marks.known, isNull);
    expect(marks.heard('boot-4-9'), Elsewhere.nothing);
    expect(marks.known, 'boot-4-9');
  });

  test('a change and a place made elsewhere are told apart', () {
    final marks = ChangeMarks()..heard('boot-4-9');
    expect(marks.heard('boot-4-10'), Elsewhere.placed);
    expect(marks.heard('boot-5-10'), Elsewhere.changed);
    marks.caughtUp();
    expect(marks.waiting, Elsewhere.nothing);
  });

  test('a change made here is no news, whichever is heard first', () {
    final marks = ChangeMarks()..heard('boot-4-9');
    marks.made('boot-5-');
    expect(marks.heard('boot-5-9'), Elsewhere.nothing);
    expect(marks.heard('boot-6-9'), Elsewhere.changed);
    marks.made('boot-6-');
    expect(marks.waiting, Elsewhere.nothing);
    marks.made('boot--10');
    expect(marks.heard('boot-6-10'), Elsewhere.nothing);
    expect(marks.heard('boot-6-11'), Elsewhere.placed);
  });

  test('a change made here never hides one made elsewhere', () {
    final marks = ChangeMarks()..heard('boot-4-9');
    marks.made('boot-6-');
    expect(marks.heard('boot-6-10'), Elsewhere.changed);
  });

  test('a change made here stays known when the page is read before it is '
      'heard', () {
    final marks = ChangeMarks()..heard('boot-4-9');
    marks
      ..made('boot-5-')
      ..made('boot--10')
      ..caughtUp();
    expect(marks.heard('boot-5-10'), Elsewhere.nothing);
    expect(marks.heard('boot-6-10'), Elsewhere.changed);
  });

  test('a server that started again is always news', () {
    final marks = ChangeMarks()..heard('boot-40-9');
    expect(marks.heard('again-0-0'), Elsewhere.restarted);
    marks.caughtUp();
    expect(marks.heard('again-0-0'), Elsewhere.nothing);
  });

  test('a late or broken mark changes nothing', () {
    final marks = ChangeMarks()..heard('boot-4-9');
    marks
      ..heard('boot-6-9')
      ..caughtUp();
    expect(marks.heard('boot-5-9'), Elsewhere.nothing);
    expect(marks.heard('nonsense'), Elsewhere.nothing);
    expect(marks.known, 'boot-6-9');
  });
}
