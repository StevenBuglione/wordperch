import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/story_book.dart';
import 'package:wordperch_playground/domain/story_plain.dart';
import 'package:wordperch_playground/domain/story_question.dart';
import 'package:wordperch_playground/domain/story_words.dart';
import 'package:wordperch_playground/studio/a2ui/story/novel.dart';
import 'package:wordperch_playground/studio/a2ui/story/science.dart';

void main() {
  const books = {'novel': novelStory, 'science': scienceStory};

  String? fault(
    Map<String, Object?> data,
    String id, [
    Map<String, Object?> change = const {},
  ]) {
    final book = StoryBook.of(data['book']);
    final row = storyRows(
      data['questions'],
    ).firstWhere((row) => row['id'] == id);
    return questionFault(
      StoryQuestion.of({...row, ...change})!,
      book,
      people: storyPeople(data['people'], book),
    );
  }

  for (final MapEntry(key: name, value: data) in books.entries) {
    test(
      'every sample question in the $name can be answered from its text',
      () {
        for (final row in storyRows(data['questions'])) {
          expect(fault(data, row.words('id')), isNull, reason: '${row['id']}');
        }
      },
    );

    test('every lit phrase in the $name is in its passage', () {
      for (final row in storyRows(data['moments'])) {
        expect(row.words('passage'), contains(row.words('lit')));
      }
    });

    test('the $name shows nothing past the reader', () {
      final book = StoryBook.of(data['book']);
      expect(
        storyMoments(data['moments'], book),
        hasLength(storyRows(data['moments']).length),
      );
      final earlier = StoryBook.of({
        ...storyRow(data['book']),
        'place': 1,
        'since': 1,
      });
      expect(storyMoments(data['moments'], earlier), isEmpty);
      expect(
        storyPeople(data['people'], earlier).every((p) => p.since <= 1),
        isTrue,
      );
    });
  }

  test('a question about a later chapter is refused', () {
    expect(fault(novelStory, 'gap', {'chapter': 24}), 'past the reader');
  });

  test('an answer that is not in the passage is refused', () {
    expect(fault(novelStory, 'place', {'lit': 'something else'}), isNotNull);
  });

  test('a speaker is refused when the passage names two of the choices', () {
    expect(
      fault(novelStory, 'voice', {
        'choices': [
          {'id': 'collins', 'text': 'Mr. Collins'},
          {'id': 'charlotte', 'text': 'Charlotte'},
          {'id': 'jane', 'text': 'Jane'},
        ],
      }),
      'the passage names someone else too',
    );
  });

  test('two events the book does not separate are refused', () {
    final rows = [
      for (final row in storyRows(novelStory['questions']))
        if (row['id'] == 'order')
          for (final choice in storyRows(row['choices']))
            choice['id'] == 'ball'
                ? {...choice, 'chapter': 16, 'at': .455}
                : choice,
    ];
    expect(
      fault(novelStory, 'order', {'choices': rows}),
      'the book does not put these in order',
    );
  });

  test('a chain is refused when the passage runs another way', () {
    expect(
      fault(scienceStory, 'order', {
        'answer': ['mice', 'cats', 'bees', 'flowers'],
      }),
      'the passage does not put these in order',
    );
  });

  test('an unknown kind of question is dropped', () {
    expect(StoryQuestion.of({'kind': 'puzzle'}), isNull);
  });

  test('every card has plain words, with and without an AI', () {
    const words = StoryWords();
    for (final data in books.values) {
      final book = StoryBook.of(data['book']);
      final moments = storyMoments(data['moments'], book);
      expect(plainCard(book, '', words), contains(book.lastLine));
      expect(
        plainRecap(book, '', '', moments, words),
        contains(moments.first.title),
      );
      expect(
        plainPeople(
          book,
          storyPeople(data['people'], book),
          storyBonds(data['bonds'], book),
          words,
        ),
        contains(storyPeople(data['people'], book).first.name),
      );
      for (final row in storyRows(data['questions'])) {
        final q = StoryQuestion.of(row)!;
        expect(plainQuestion(q, words), isNot(contains(q.note)));
        expect(plainQuestion(q, words, settled: true), contains(q.passage));
      }
    }
  });
}
