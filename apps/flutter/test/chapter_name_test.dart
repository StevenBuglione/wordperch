import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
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

  test('An audiobook file without a title is a part of the recording', () {
    String said(String? title, [String language = 'en']) =>
        recordedName(ReaderStrings(language), title, 2, 12);
    expect(said(null), 'Part 3 of 12');
    expect(said('  ', 'es'), 'Parte 3 de 12');
    expect(said('Opening credits'), 'Opening credits');
    expect(said('Chapter 1'), 'Chapter 1');
    expect(said('Capítulo 1', 'es'), 'Capítulo 1');
    expect(
      sectionName(const ReaderStrings('en'), {
        'title': null,
        'chapter': 3,
        'part': 3,
        'parts': 12,
      }),
      'Part 3 of 12',
    );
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

  test('A chapter’s number is only the one its name says', () {
    for (final (title, said) in [
      (null, null),
      ('  ', null),
      ('The Tern', null),
      ('CHAPTER XIII. MUTUAL AFFINITIES', 13),
      ('1. The Tern', 1),
      ('Part One', null),
      ('Chapter 2', 2),
    ]) {
      expect(saidNumber(title), said, reason: title);
    }
  });

  testWidgets('A section without a name is told by its own first words', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      final words = tour.context.words;
      for (final (section, said) in <(Json, String?)>[
        ({'chapter': 3}, null),
        ({'chapter': 3, 'opening': 'The tide was out'}, '“The tide was out”'),
        ({'opening': '“Well?” she said'}, '“‘Well?’ she said”'),
        ({'opening': '1984 was a cold year…'}, '“1984 was a cold year…”'),
        ({'picture': true}, 'Picture'),
        ({'title': 'Low Water', 'opening': 'The tide'}, 'Low Water'),
        ({'title': 'Chapter 4', 'chapter': 9}, 'Chapter 4'),
      ]) {
        expect(sectionName(words, section), said, reason: '$section');
      }
    });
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
