import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/book_outline.dart';

void main() {
  test('A name that carries its own number is not numbered twice', () {
    expect(saysItsNumber('Chapter 4', 4), isTrue);
    expect(saysItsNumber('4. What the Pilot Knew', 4), isTrue);
    expect(saysItsNumber('What the Pilot Knew', 4), isFalse);
  });

  test('A heading that is only the number is said like the pill says it', () {
    for (final name in [
      'Chapter XXIII',
      'CHAPTER 23.',
      'XXIII',
      'Capítulo 23',
    ]) {
      expect(onlyItsNumber(name, 23), isTrue, reason: name);
    }
    expect(onlyItsNumber('Chapter IX', 9), isTrue);
    for (final name in ['Chapter I', 'Chapter 23: Low Tide', 'Civil', '']) {
      expect(onlyItsNumber(name, 23), isFalse, reason: name);
    }
  });

  OutlineEntry row(String title, {int depth = 0, int section = 0}) =>
      (title: title, depth: depth, section: section, offset: 0);

  test('The number a book prints in its contents is read from there', () {
    for (final (title, number) in [
      ('CHAPTER XXIV.', 24),
      ('Chapter 24: Low Tide', 24),
      ('Capítulo IX', 9),
      ('XXIV', 24),
      ('IV. The Bell', 4),
      ('24. The Bell', 24),
      ('The Bell', null),
      ('Chapter One', null),
      ('Civil', null),
      ('C. S. Lewis', null),
      ('L.', null),
      ('Vic. Remembers', null),
      ('I Remember', null),
      ('1984', null),
      ('300 Days', null),
      ('', null),
    ]) {
      expect(numberSaidBy(row(title)), number, reason: title);
    }
  });

  test('A numbered part inside a chapter is not the chapter', () {
    expect(numberSaidBy(row('2. The History', depth: 1)), isNull);
    expect(numberSaidBy(row('Chapter 2', depth: 1)), 2);
  });

  test('Files say nothing about chapters when several share one', () {
    expect(chaptersShareFiles([row('Tern'), row('Bell')]), isTrue);
    expect(chaptersShareFiles([row('Tern'), row('Bell', section: 1)]), isFalse);
    expect(chaptersShareFiles([row('Part One'), row('Tern')]), isFalse);
    expect(chaptersShareFiles([row('Tern'), row('Ropes', depth: 1)]), isFalse);
  });
}
