import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/study_entry.dart';
import 'package:wordperch_playground/domain/study_forms.dart';

void main() {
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
}
