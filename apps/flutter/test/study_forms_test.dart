import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/note_facts.dart';
import 'package:wordperch_playground/domain/study_entry.dart';
import 'package:wordperch_playground/domain/study_forms.dart';

void main() {
  test('A piece of a note shows its words without the divider or marker', () {
    final cases = <String, NoteWords>{
      const StudyEntry(
        EntryFormat.flashcard,
        'Two ropes.\n\nWhich holds?',
        back: 'The left one.',
      ).body: (
        front: 'Two ropes.\n\nWhich holds?',
        back: 'The left one.',
      ),
      'Q?\n\n---\n\nA\n\n#flashcard': (front: 'Q?', back: 'A'),
      'Q?\n\nA\n\n#flashcard\n': (front: 'Q?', back: 'A'),
      'Idea\n\nReason\n\n#reflection': (front: 'Idea', back: 'Reason'),
      'Q?\n\n---\n\nA\n\n---\n\nB\n\n#flashcard': (front: 'Q?', back: 'A\n\nB'),
      'Q?\n\n---\n\n\n\n#flashcard': (front: 'Q?', back: ''),
      'Q?\n\n---\n\n#flashcard': (front: 'Q?', back: ''),
      'Q?\n\n#flashcard': (front: 'Q?', back: ''),
      'Q?\n\n---\n\nA cut sho': (front: 'Q?\n\nA cut sho', back: ''),
      'Told simply.\n\n#explanation': (front: 'Told simply.', back: ''),
      'So far.\n\n#recap': (front: 'So far.', back: ''),
      'Mine #tides': (front: 'Mine #tides', back: ''),
      'One\n\n---\n\nTwo': (front: 'One\n\nTwo', back: ''),
      'A --- dash\n|---|': (front: 'A --- dash\n|---|', back: ''),
      '#recap': (front: '#recap', back: ''),
      '': (front: '', back: ''),
    };
    for (final MapEntry(key: body, value: words) in cases.entries) {
      expect(noteWords(body), words, reason: body);
      expect(noteText(body), isNot(matches(RegExp(r'^---$', multiLine: true))));
    }
    expect(noteText('Q?\n\n---\n\nA\n\n#flashcard'), 'Q?\n\nA');
    expect(notePiece('B.\n\nQ?\n\n---\n\nA\n\n#flashcard'), 'B.\nQ?\nA');
  });

  test('A Notebook row reads the question and never the divider', () {
    for (final body in [
      'Q?\n\n---\n\nA\n\n#flashcard',
      'Q?\n\n---\n\n#flashcard',
      'Q?\n\n#flashcard',
    ]) {
      expect(NoteFacts({'id': 'a', 'body': body}).brief, 'Q?', reason: body);
    }
    expect(
      NoteFacts({'id': 'a', 'body': 'One\n\n---\n\nTwo #tides'}).brief,
      'One\nTwo',
    );
  });

  test(
    'Entry only accepts known native field bindings and preserves server order',
    () {
      const order = {
        'card': ['Question', 'Answer'],
        'reflection': ['Idea', 'Tags', 'Reason'],
        'note': ['Thought', 'Tags'],
        'unknown': ['No widget'],
      };
      final parsed = StudyForms.parse(order);
      expect(parsed.formats, [
        EntryFormat.flashcard,
        EntryFormat.reflection,
        EntryFormat.note,
      ]);
      expect(parsed.tags(EntryFormat.flashcard), false);
      expect(parsed.tags(EntryFormat.reflection), true);
      for (final invalid in [
        null,
        <String, Object>{},
        {
          'note': ['Thought'],
        },
        for (final fields in [
          ['Answer', 'Question'],
          ['Question', 'Secret'],
          ['Question', 'Answer', 'Tags', 'Tags'],
          ['Question', 55],
          'Question',
        ])
          {...order, 'card': fields},
      ]) {
        expect(StudyForms.parse(invalid), same(StudyForms.defaults));
      }
    },
  );

  test(
    'switching uses the first paragraph as the question, preserving the remaining answer',
    () {
      const body = 'An idea\n\nFirst reason\n\nSecond reason';
      final source = StudyEntry.parse(body);
      final card = source.convert(EntryFormat.flashcard);
      expect(card.front, 'An idea');
      expect(card.back, 'First reason\n\nSecond reason');
      expect(card.body, '$body\n\n#flashcard');
      final reflection = card.convert(EntryFormat.reflection);
      expect(reflection.body, '$body\n\n#reflection');
      expect(reflection.convert(EntryFormat.note).body, body);
      expect(
        StudyEntry.parse('One').convert(EntryFormat.flashcard).front,
        'One',
      );
      expect(
        StudyEntry.parse('One').convert(EntryFormat.flashcard).complete,
        false,
      );
      expect(
        StudyEntry.parse('').convert(EntryFormat.flashcard).changedFrom(''),
        false,
      );
      expect(StudyEntry.parse('  One ').changedFrom('One'), false);
    },
  );

  test(
    'mention and tag suggestions respect the cursor, token boundaries, order and limit',
    () {
      EntryHint? hint(String word, {int? cursor}) => entryHint(
        word,
        cursor ?? word.length,
        ['Aria West', 'Jo Wells', 'Wes'],
        ['west', 'wave', 'water', 'wind', 'wood', 'whale'],
      );
      final mention = hint('one @we now', cursor: 7)!;
      expect((mention.from, mention.to), (4, 7));
      expect(mention.choices, ['@Aria West', '@Jo Wells', '@Wes']);
      expect(hint('#w')!.choices, [
        '#west',
        '#wave',
        '#water',
        '#wind',
        '#wood',
      ]);
      expect(hint('a#we'), isNull);
      expect(hint('mail@we'), isNull);
      expect(hint('#west'), isNull);
      expect(hint('@', cursor: 5), isNull);
      expect(hint('@', cursor: -1), isNull);
    },
  );

  test("A note says its chapter, never the name of the book's file", () {
    for (final file in ['a.xhtml', 'text/part-1', 'B.HTM', 'notes.md']) {
      expect(NoteFacts({'id': 'a', 'chapter': file}).location, '');
    }
    expect(
      NoteFacts(const {'id': 'a', 'chapter': 'Chapter 4'}).location,
      'Chapter 4',
    );
  });
}
