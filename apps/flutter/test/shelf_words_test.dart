import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/shelf_draft.dart';
import 'package:wordperch_playground/reader/collections/shelf_words.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/import_words.dart';

void main() {
  const english = ReaderStrings('en'), spanish = ReaderStrings('es');
  ShelfDraft smart(Map<String, dynamic> rules) =>
      ShelfDraft(true, original: {'name': 'Evenings', 'rules': rules});

  test('a smart shelf says its rules in the language of the app', () {
    final draft = smart({
      'genres': ['Mystery', 'Fantasy', 'Travel'],
      'authors': ['a'],
      'states': ['unread', 'reading'],
      'addedWithinDays': 30,
      'maxHours': 4,
    });
    expect(
      shelfRules(english, draft),
      'Mystery or Fantasy or Travel · 1 author · Unread or Reading · Last month · Under 4 hours',
    );
    expect(shelfRules(spanish, draft), contains('Mystery o Fantasy o Travel'));
    expect(shelfRules(spanish, draft), isNot(contains('Unread')));
    expect(shelfRules(english, smart({})), 'Every book');
  });

  test('every choice of a rule has words in both languages', () {
    for (final MapEntry(key: field, value: keys)
        in ShelfDraft.choices.entries) {
      expect(shelfChoices(english, field).keys, keys);
      expect(shelfChoices(spanish, field).keys, keys);
    }
  });

  test('every problem with a shelf is said in both languages', () {
    for (final problem in ShelfProblem.values) {
      expect(shelfProblem(english, problem), isNotEmpty);
      expect(
        shelfProblem(spanish, problem),
        isNot(shelfProblem(english, problem)),
      );
    }
  });

  test('an import says what it put back and what is missing', () {
    final result = {
      'notes': 2,
      'helpers': 1,
      'alreadyHere': 3,
      'missingBooks': ['Persuasion'],
    };
    expect(
      importReport(english, result),
      'Put back 2 notes, 1 helper. 3 already here, left as they were. '
      "1 book isn't in your library here: Persuasion.",
    );
    expect(importReport(spanish, result), contains('2 notas, 1 ayudante'));
    expect(importReport(english, {}), 'Nothing new to put back.');
  });
}
