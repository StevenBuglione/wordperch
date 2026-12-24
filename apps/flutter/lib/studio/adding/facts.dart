import '../front/books.dart';
import 'samples.dart';

class Known {
  const Known(this.value, this.from);
  final String value, from;
}

class BookFact {
  const BookFact(
    this.label,
    this.value,
    this.from, {
    this.others = const [],
    this.book = false,
    this.long = false,
  });
  final String label, value, from;
  final List<Known> others;
  final bool book, long;

  bool get yours => from == byYou;
}

const byYou = 'Changed by you';
const bySomeone = 'Changed in WordPerch';
const openLibrary = 'From Open Library';
const county = 'From County Libraries';
const inFile = 'From the file';

class BookFacts {
  const BookFacts(
    this.book,
    this.cover,
    this.main,
    this.more, {
    this.found = true,
    this.onlyYou = false,
    this.library,
  });
  final FrontBook book;
  final String? library;
  final String cover;
  final List<BookFact> main, more;
  final bool found, onlyYou;
}

final crossingFacts = BookFacts(
  crossing,
  openLibrary,
  const [
    BookFact(
      'Title',
      'The Winter Crossing',
      byYou,
      others: [
        Known('The Winter Crossing: A Harbour Novel', openLibrary),
        Known('linden harbour4 FINAL', inFile),
      ],
    ),
    BookFact(
      'Author',
      'Mae Linden',
      'As on your other books',
      others: [Known('LINDEN, M.', inFile)],
    ),
    BookFact('Series', 'The Harbour Novels, book 4', openLibrary),
    BookFact(
      'About',
      'The last ferry before the ice leaves Eastness with forty people and one '
          'name too many on the list. Mara has until morning to find out who '
          'isn’t there.',
      openLibrary,
      long: true,
    ),
  ],
  const [
    BookFact('Published', '2008', openLibrary),
    BookFact('Publisher', 'Quayside Press', inFile),
    BookFact('Language', 'English', inFile),
    BookFact('Kind', 'Mystery', openLibrary),
    BookFact('Set in', 'A northern harbour, 1950s', county),
    BookFact('Read next', 'Harbour Lights', county),
    BookFact('ISBN', '978-0-00-000004-2', 'Printed in the book'),
  ],
  onlyYou: true,
);

final sharedFacts = BookFacts(
  crossing,
  crossingFacts.cover,
  crossingFacts.main,
  crossingFacts.more,
);

const _fromKavita = 'From Kavita';

const connectedFacts = BookFacts(
  blueRoom,
  _fromKavita,
  [
    BookFact(
      'Title',
      'The Blue Room',
      byYou,
      others: [Known('Blue Room, The', _fromKavita)],
    ),
    BookFact('Author', 'Lena Park', _fromKavita),
    BookFact(
      'About',
      'A painter rents a room that is blue in every picture ever taken of it, '
          'and white whenever she looks.',
      openLibrary,
      long: true,
    ),
  ],
  [
    BookFact('Published', '2015', _fromKavita),
    BookFact('Language', 'English', _fromKavita),
    BookFact('Kind', 'Literary fiction', openLibrary),
  ],
  library: 'Kavita',
);

final connectedToReader = BookFacts(
  blueRoom,
  _fromKavita,
  [
    const BookFact('Title', 'The Blue Room', bySomeone),
    ...connectedFacts.main.skip(1),
  ],
  connectedFacts.more,
  library: 'Kavita',
);

final poemsFacts = BookFacts(
  poemsBare,
  'Drawn by WordPerch',
  const [BookFact('Title', 'Poems', inFile)],
  const [BookFact('Language', 'English', inFile)],
  onlyYou: true,
);

final ledgerFacts = BookFacts(
  ledger,
  'Drawn by WordPerch',
  const [BookFact('Title', 'household_ledger_v3', 'The file’s name')],
  const [BookFact('Language', 'English', inFile)],
  found: false,
);
