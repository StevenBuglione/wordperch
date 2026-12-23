import '../../data/api.dart';

class SampleCards {
  final _left = {
    'mara': 'Who carries the lantern to the gate?\n\n---\n\nMara',
    'map':
        'What is missing from the old map?\n\n---\n\nThe bridge below the mill',
    'bell':
        'When does the bell ring?\n\n---\n\nBefore anyone has reached the gate',
    'key': 'Who has the second key?\n\n---\n\nJory',
    'mill':
        'Where does the river turn?\n\n---\n\nPast the mill, where the path ends',
  };

  int get due => _left.length;

  void graded(String review) => _left.remove(review);

  List<Json> get notes {
    final now = DateTime.now().millisecondsSinceEpoch;
    return [
      for (final (at, MapEntry(:key, :value)) in _left.entries.indexed)
        {
          'id': 'card-$key',
          'kind': 'note',
          'bookId': 'test',
          'bookTitle': 'The River Gate',
          'body': '$value\n\n#flashcard',
          'createdAt': now - 3600000 * (at + 1),
          'updatedAt': now - 3600000 * (at + 1),
          'revision': 1,
          'review': {
            'id': key,
            'revision': 1,
            'due': true,
            'dueAt': now - 60000 * (at + 1),
            'streak': at % 3,
          },
        },
    ];
  }
}

final sampleCards = SampleCards();
