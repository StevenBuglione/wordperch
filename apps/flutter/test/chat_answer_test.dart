import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart';
import 'package:wordperch_playground/domain/chat_answer.dart';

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
    expect(lookedUp(message), 'Opened 1 chapter, checked the contents');
    expect(problemText(message, null), isNull);
  });
}
