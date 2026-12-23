import '../../data/api.dart';
import 'cards.dart';

class SampleMemory {
  final _off = <String>{};
  int _learned = 0;
  bool _forgotten = false, onlyLater = false;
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
    'createdAt': 1,
    'updatedAt': 1,
    'sources': [
      {'thread': thread, 'message': 'answer', 'title': title},
    ],
  };

  Json space(String book, String title, List<Json> chats) {
    final now = DateTime.now().millisecondsSinceEpoch;
    final known = book == 'test';
    return {
      'book': book,
      'title': title,
      'ai': !_off.contains(book),
      'chats': _off.contains(book) ? <Json>[] : chats.take(50).toList(),
      'chatCount': chats.length,
      'laterChats': 0,
      'archivedChats': 0,
      'known': known && !onlyLater && !_off.contains(book) ? _known : <Json>[],
      'laterKnown': known && !_forgotten ? 1 : 0,
      'highlights': {
        'count': known ? 12 : 0,
        'newest': [
          if (known)
            _mark(
              'h1',
              'The bridge had been there on every map her mother drew, and it was not there now.',
              '',
              now - 7200000,
            ),
        ],
      },
      'notes': {
        'count': known ? 3 : 0,
        'newest': [
          if (known)
            _mark(
              'n1',
              'A bell rang from the water, though no boat was near.',
              'Same bell as the opening page?',
              now - 3600000,
            ),
        ],
      },
      'cardsDue': known ? sampleCards.due : 0,
      'hasRecap': known,
      'hasQuiz': known,
    };
  }

  static Json _mark(String id, String quote, String words, int at) => {
    'id': id,
    'quote': quote,
    'text': words,
    'chapter': 1,
    'href': 'one.xhtml',
    'start': 0,
    'end': quote.length,
    'updatedAt': at,
  };

  void turnOff(String book, {required bool off}) =>
      off ? _off.add(book) : _off.remove(book);

  void learn() => _known = [
    _line(
      'learned-${++_learned}',
      'You think the ferryman knew about the lower gate all along.',
      'crossing',
      'The missing bridge',
    ),
    ..._known,
  ];

  void forget(String id) => _known = [
    for (final line in _known)
      if (line['id'] != id) line,
  ];

  void forgetAll() {
    _known = [];
    _forgotten = true;
  }

  Json? correct(String id, String words) {
    _known = [
      for (final line in _known)
        line['id'] == id ? {...line, 'text': words, 'byReader': true} : line,
    ];
    return _known.where((line) => line['id'] == id).firstOrNull;
  }
}
