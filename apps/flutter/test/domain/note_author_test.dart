import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/note_facts.dart';

void main() {
  test('a note names the agent that added it, and only then', () {
    expect(
      NoteFacts({'id': 'a', 'author': ' Desk helper '}).author,
      'Desk helper',
    );
    for (final own in [
      {'id': 'a'},
      {'id': 'a', 'author': null},
      {'id': 'a', 'author': '  '},
      {'id': 'a', 'body': 'Added by Desk helper'},
    ]) {
      expect(NoteFacts(own).author, isEmpty);
    }
  });
}
