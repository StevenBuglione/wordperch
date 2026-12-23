import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/chat_answer.dart';

void main() {
  test('a saved talk keeps its pictures, and other cards stay out', () {
    final message = {
      'role': 'assistant',
      'parts': [
        {'type': 'text', 'text': 'Mara keeps the lamp.'},
        {
          'type': 'card',
          'kind': 'picture',
          'data': {'surface': 'web', 'plain': 'Mara and Jory.'},
        },
        {
          'type': 'card',
          'kind': 'quiz',
          'data': {'surface': 'no'},
        },
        {
          'type': 'moments',
          'items': [
            {'surface': 'edge', 'plain': 'Mara is named.'},
          ],
        },
      ],
    };
    expect(keptPictures(message).map((one) => one['surface']), ['edge', 'web']);
    expect(keptPictures({'role': 'assistant', 'parts': <Object>[]}), isEmpty);
  });
}
