import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/notebook.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/reader/notebook_index.dart';

Json card(String id, String book, {bool due = true, int at = 1}) => {
  'id': id,
  'kind': 'note',
  'bookId': book,
  'bookTitle': 'Same title',
  'body': 'Front\n\n---\n\nBack\n\n#flashcard',
  'createdAt': 1,
  'review': {'id': id, 'revision': 1, 'due': due, 'dueAt': at, 'streak': 0},
};

void main() {
  test(
    'a book reviews only its own cards that are due, oldest first',
    () async {
      final notes = [
        card('late', 'gate', at: 9),
        card('other', 'tides'),
        card('early', 'gate', at: 2),
        card('resting', 'gate', due: false),
      ];
      final api = Api(
        Uri.parse('https://example.test/'),
        client: MockClient(
          (_) async => http.Response(jsonEncode({'notes': notes}), 200),
        ),
      );
      final index = NotebookIndex(Notebook(Annotations(api, 'reader')));
      addTearDown(index.dispose);
      await index.load(all: true);
      expect(index.dueIn('gate').map((note) => note['id']), ['early', 'late']);
      expect(index.dueIn('missing'), isEmpty);
    },
  );
}
