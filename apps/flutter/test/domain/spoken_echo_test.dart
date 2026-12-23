import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/spoken_echo.dart';

const _river =
    'Only the river had changed. It was wider now, and the little bridge had gone.';

String _words(String quote, String said) {
  final words = quote.split(' ');
  final lit = spokenEcho(quote, said).toList()..sort();
  return lit.map((i) => words[i]).join(' ');
}

void main() {
  test('words light as they are read aloud', () {
    expect(_words(_river, 'Only the river'), 'Only the river');
    expect(
      _words(_river, 'Listen. Only the river had changed. It was wider'),
      'Only the river had changed. It was wider',
    );
    expect(_words(_river, _river), _river);
  });

  test('a paraphrase lights only the words it shares', () {
    expect(_words(_river, 'The river is wider'), 'river wider');
    expect(
      _words(
        'The elephant is reckoned the slowest breeder of all known animals',
        'If even elephants get out of hand',
      ),
      'elephant',
    );
  });

  test('the light follows the sentence being spoken', () {
    expect(_words(_river, 'The river is wider. Let me draw it'), '');
  });

  test('small words alone light nothing, and silence is harmless', () {
    expect(_words(_river, 'It had the and now'), '');
    expect(spokenEcho(_river, ''), isEmpty);
    expect(spokenEcho('', 'The river'), isEmpty);
  });
}
