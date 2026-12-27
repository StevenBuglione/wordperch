import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/book_outline.dart';
import 'package:wordperch_playground/domain/note_facts.dart';
import 'package:wordperch_playground/reader/chapter_name.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/notes/placed.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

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
      ('He rode a black horse. CHAPTER III.', 3),
      ('“On the Stairs.” CHAPTERXXVII.', 27),
      ('The Bell', null),
      ('The Last Chapter I Knew', null),
      ('Chapter Civil', null),
      ('Chapters', null),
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

  test('A counted file is a chapter’s number only when it has no name', () {
    for (final (counted, title, said) in [
      (7, null, 7),
      (7, '  ', 7),
      (7, 'The Tern', null),
      (15, 'CHAPTER XIII. MUTUAL AFFINITIES', 13),
      (3, '1. The Tern', 1),
      (3, 'Part One', null),
      (null, 'Chapter 2', 2),
    ]) {
      expect(saidNumber(counted, title), said, reason: '$counted $title');
    }
  });

  testWidgets('A printed heading is said the way the app says chapters', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      final words = tour.context.words;
      for (final (number, title, said) in [
        (null, 'CHAPTER XXIV.', 'Chapter 24'),
        (6, 'CHAPTER XXIV.', 'Chapter 24'),
        (null, '“Entirely mistaken.” CHAPTER XXIII.', 'Chapter 23'),
        (null, 'A black horse. CHAPTER III. The Ball', 'Chapter 3, The Ball'),
        (4, 'Chapter 4: Low Tide', 'Chapter 4: Low Tide'),
        (null, 'Preface', 'Preface'),
        (2, null, 'Chapter 2'),
      ]) {
        expect(namedChapter(words, number, title), said, reason: title);
      }
    });
  });

  testWidgets('A kept note says the name of its chapter in the same words', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(390, 844), (tour) async {
      final words = tour.context.words;
      String place(Object? chapter, String? title, {String? placement}) =>
          NoteFacts({
            'id': 'n',
            'chapter': ?chapter,
            'chapterTitle': ?title,
            'placement': ?placement,
          }).placeIn(words);
      expect(place('Chapter 7', 'The Oiled Gate'), 'Chapter 7, The Oiled Gate');
      expect(place('Chapter 7', null), 'Chapter 7');
      expect(place('text/part-2.xhtml', 'Part Two'), 'Part Two');
      expect(place('text/part-2.xhtml', null), isEmpty);
      for (final file in [
        'part-2.xhtml',
        'part-2.html',
        'PART-2.HTM',
        'part-2.xml',
        'part-2.xhtml#7',
      ]) {
        expect(place(file, 'Part Two'), 'Part Two', reason: file);
        expect(place(file, null), isEmpty, reason: file);
      }
      expect(place('The .html Years', null), 'The .html Years');
      expect(place('Chapter 7', 'The Oiled Gate', placement: 'left'), isEmpty);
    });
  });
}
