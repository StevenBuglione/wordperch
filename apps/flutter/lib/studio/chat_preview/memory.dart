import '../../data/api.dart';
import '../../domain/chat_memory.dart';
import '../../reader/chats/memory.dart';
import 'cards.dart';

class SampleSpaces extends BookSpaces {
  var _known = <Json>[
    _line(
      'map',
      'The old map shows a bridge that is no longer there, and you think someone removed it on purpose.',
      'crossing',
      'The missing bridge',
    ),
    _line(
      'jory',
      'You trust Mara more than Jory.',
      'ferry',
      'Who has the second key',
    ),
    _line(
      'names',
      'You like a short list of names before each new chapter.',
      'long-title',
      'Everything the mapmaker’s daughter',
    ),
    _line(
      'bell',
      'Why the bell rings before anyone reaches the gate is still open.',
      'crossing',
      'The missing bridge',
    ),
  ];

  static Json _line(String id, String words, String thread, String title) => {
    'id': id,
    'text': words,
    'kind': 'view',
    'byReader': false,
    'sources': [
      {'thread': thread, 'message': 'answer', 'title': title},
    ],
  };

  @override
  Future<BookSpace?> read(String book) async {
    if (book != 'test') return BookSpace({'book': book});
    final now = DateTime.now().millisecondsSinceEpoch;
    return BookSpace({
      'book': book,
      'title': 'The River Gate',
      'ai': true,
      'chatCount': 3,
      'laterChats': 0,
      'known': _known,
      'laterKnown': 1,
      'highlights': {
        'count': 12,
        'newest': [
          {
            'id': 'h1',
            'quote':
                'The bridge had been there on every map her mother drew, and it was not there now.',
            'chapter': 1,
            'updatedAt': now - 7200000,
          },
        ],
      },
      'notes': {
        'count': 3,
        'newest': [
          {
            'id': 'n1',
            'quote': 'A bell rang from the water, though no boat was near.',
            'text': 'Same bell as the opening page?',
            'chapter': 1,
            'updatedAt': now - 3600000,
          },
        ],
      },
      'cardsDue': sampleCards.due,
      'hasRecap': true,
      'hasQuiz': true,
    });
  }

  @override
  Future<void> forget(String id) async {
    _known = [
      for (final line in _known)
        if (line['id'] != id) line,
    ];
    notifyListeners();
  }

  @override
  Future<void> forgetAll(String book) async {
    _known = [];
    notifyListeners();
  }

  @override
  Future<void> correct(String id, String words) async {
    _known = [
      for (final line in _known)
        line['id'] == id ? {...line, 'text': words, 'byReader': true} : line,
    ];
    notifyListeners();
  }
}

const sampleProject = ChatProject(
  id: 'water',
  name: 'Books about water',
  goal: 'Compare how each one uses the sea',
  books: [
    (id: 'v1', title: 'The Last Light'),
    (id: 'test', title: 'The River Gate'),
    (id: 'v3', title: 'A World of Tides'),
  ],
  chats: {'three-mysteries', 'lamp', 'moon', 'crossing', 'estuary'},
  known: [
    KnownLine.of(
      'sea',
      'All three open with someone waiting for the water to change.',
      sources: [
        (thread: 'three-mysteries', title: 'Three mysteries by the water'),
      ],
    ),
    KnownLine.of(
      'tide',
      'You want the real science of tides beside the two stories.',
      sources: [(thread: 'moon', title: 'Why there are two tides a day')],
    ),
  ],
);
