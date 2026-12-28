import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/domain/book_answer.dart';
import 'package:wordperch_playground/domain/chat_answer.dart';
import 'package:wordperch_playground/reader/chat/chat_words.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

const _question = 'Who rang?';
const _moment = {
  'label': 'The bell',
  'chapter': 1,
  'quote': 'Jory rang the bell',
  'href': 'one',
  'start': 8,
  'end': 26,
};

List<AnswerBlock> _shown({String? program, List<String> parts = const []}) =>
    BookAnswer.fromJson({
      'question': _question,
      'title': 'The bell',
      'upTo': 3,
      'written': true,
      'facts': ['Jory rang it.'],
      'moments': [_moment, _moment],
      'openUi': ?program,
      if (parts.isNotEmpty) 'components': parts,
    }, _question).layout;

void main() {
  test(
    'a saved answer that names only its program opens in the same order',
    () {
      expect(_shown(program: 'root = Stack([Trail(), Summary()])'), [
        AnswerBlock.trail,
        AnswerBlock.summary,
      ]);
      expect(
        _shown(program: 'root = Stack([Recall(), Summary(), Sources()])'),
        [AnswerBlock.recall, AnswerBlock.summary, AnswerBlock.sources],
      );
      expect(_shown(program: 'root = Stack([Summary(), Sources()])'), [
        AnswerBlock.summary,
        AnswerBlock.sources,
      ]);
    },
  );

  test('an answer about a note is shown before the book has a place', () {
    BookAnswer answer(int? upTo) => BookAnswer.fromJson({
      'question': _question,
      'title': 'Your passage',
      'upTo': upTo,
      'moments': [
        {..._moment, 'chapter': 2},
      ],
    }, _question);
    expect(answer(null).moments, hasLength(1));
    expect(answer(2).moments, hasLength(1));
    expect(() => answer(1), throwsFormatException);
  });

  test('an answer without a program is laid out by its parts', () {
    const program = 'root = Stack([Summary(), Trail()])';
    const parts = ['Summary', 'Trail'];
    expect(_shown(parts: parts), [AnswerBlock.summary, AnswerBlock.trail]);
    expect(_shown(parts: parts), _shown(program: program, parts: parts));
  });

  test('a chat saved with an OpenUI card opens and shows its text', () {
    final page = AiThreadPage.fromJson({
      'thread': {
        'id': 't',
        'title': 'The bell',
        'mode': 'ask',
        'createdAt': 1,
        'updatedAt': 1,
      },
      'messages': [
        {
          'id': 'm',
          'thread': 't',
          'role': 'assistant',
          'createdAt': 1,
          'parts': [
            {'type': 'text', 'text': 'Jory rang it.'},
            {
              'type': 'openui',
              'program': 'root = Stack([Summary(), Trail()])',
              'components': ['Summary', 'Trail'],
            },
            {'type': 'citation', ..._moment},
          ],
        },
      ],
    });
    final message =
        (page.toJson()['messages'] as List).single as Map<String, dynamic>;
    expect(bodyText(message), 'Jory rang it.');
    expect(parts(message, 'citation').single['quote'], 'Jory rang the bell');
    expect(problemText(const ReaderStrings('en'), message, null), isNull);
  });
}
