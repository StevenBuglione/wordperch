import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/domain/chat_answer.dart';
import 'package:wordperch_playground/reader/chat/chat_words.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';

Map<String, dynamic> _thought(String text, {int? seconds}) => {
  'type': 'reasoning',
  'text': text,
  'state': 'done',
  'source': 'summary',
  'startedAt': 1,
  'seconds': ?seconds,
};

Map<String, dynamic> _step(String id, String tool, String state) => {
  'type': 'tool_call',
  'callId': id,
  'tool': tool,
  'label': 'Step $id',
  'input': '1',
  'state': state,
};

void main() {
  test('a chat whose answer thought between its steps opens as before', () {
    final page = AiThreadPage.fromJson({
      'thread': {
        'id': 't',
        'title': 'Mara',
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
            _thought('Let me look.', seconds: 12),
            _step('1', 'list_chapters', 'done'),
            _thought('It is early on.'),
            _step('2', 'get_chapter', 'done'),
            _step('3', 'get_chapter', 'refused'),
            _thought('That is enough.'),
            {'type': 'text', 'text': 'Mara keeps the lamp.'},
          ],
        },
      ],
    });
    final message =
        (page.toJson()['messages'] as List).single as Map<String, dynamic>;
    expect(parts(message, 'reasoning').map((part) => part['text']), [
      'Let me look.',
      'It is early on.',
      'That is enough.',
    ]);
    expect(bodyText(message), 'Mara keeps the lamp.');
    expect(
      lookedUp(const ReaderStrings('en'), message),
      'Opened 1 chapter, checked the contents',
    );
    expect(problemText(const ReaderStrings('en'), message, null), isNull);
  });

  test('a copied answer says what its picture shows, where it stood', () {
    final message = <String, dynamic>{
      'role': 'assistant',
      'parts': [
        {'type': 'text', 'text': 'Mara carries the lamp.'},
        {
          'type': 'card',
          'kind': 'picture',
          'data': {'surface': 'agent-web', 'plain': 'Mara and the lamp.'},
        },
        {
          'type': 'card',
          'kind': 'timeline',
          'data': {'plain': 'An older card.'},
        },
        {'type': 'text', 'text': 'Nobody else does.'},
        {'type': 'citation', 'label': 'Chapter 1'},
      ],
    };
    expect(
      copiedText(message),
      'Mara carries the lamp.\n\nMara and the lamp.\n\nNobody else does.',
    );
  });
}
