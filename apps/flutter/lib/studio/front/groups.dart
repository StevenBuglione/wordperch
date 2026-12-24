import 'books.dart';

class Volume {
  const Volume(this.number, this.book);
  const Volume.missing(int this.number) : book = null;
  final num? number;
  final FrontBook? book;
  bool get finished => book?.state == Shelved.finished;
  String get label => number == null ? '' : 'Book $number';
}

class FrontSeries {
  const FrontSeries(this.name, this.author, this.genre, this.volumes);
  final String name, author, genre;
  final List<Volume> volumes;

  List<Volume> get ordered => [
    for (final volume in volumes)
      if (volume.number != null) volume,
  ];
  List<Volume> get beside => [
    for (final volume in volumes)
      if (volume.number == null) volume,
  ];
  List<FrontBook> get books => [for (final volume in volumes) ?volume.book];
  int get read => books.where((b) => b.state == Shelved.finished).length;
  bool get begun => books.any((b) => b.state != Shelved.unread);
  int get left => books.fold(
    0,
    (sum, b) => sum + (b.state == Shelved.finished ? 0 : b.left ?? b.minutes),
  );

  Volume? get next =>
      volumes.where((v) => v.book?.state == Shelved.reading).firstOrNull ??
      volumes.where((v) => v.book?.state == Shelved.unread).firstOrNull;

  int? get skipped {
    final target = next;
    if (target == null || target.book!.state == Shelved.reading) return null;
    final before = ordered.takeWhile((v) => v != target).toList();
    return before.isNotEmpty && before.last.book == null
        ? before.last.number!.toInt()
        : null;
  }

  List<FrontBook> get front {
    final all = books;
    final at = next == null ? 0 : all.indexOf(next!.book!);
    return [...all.skip(at), ...all.take(at).toList().reversed];
  }
}

class FrontAuthor {
  const FrontAuthor(
    this.first,
    this.last,
    this.books, {
    this.series = const [],
    this.shared = const {},
  });
  final String first, last;
  final List<FrontBook> books;
  final List<FrontSeries> series;
  final Map<FrontBook, String> shared;

  String get name => first.isEmpty ? last : '$first $last';
  int get read => books.where((b) => b.state == Shelved.finished).length;
  FrontBook? get reading =>
      books.where((b) => b.state == Shelved.reading).firstOrNull;
  List<FrontBook> get alone {
    final grouped = {for (final one in series) ...one.books};
    return [
      for (final book in books)
        if (!grouped.contains(book)) book,
    ];
  }

  (String, FrontBook)? get next {
    if (reading case final book?) return ('Reading now', book);
    final begun = [
      ...series.where((s) => s.begun),
      ...series,
    ].where((s) => s.next != null).firstOrNull;
    if (begun != null) {
      final volume = begun.next!;
      return (
        begun.begun ? 'Next in ${begun.name}' : 'First in ${begun.name}',
        volume.book!,
      );
    }
    final unread = books.where((b) => b.state == Shelved.unread).toList()
      ..sort((a, b) => a.minutes.compareTo(b.minutes));
    return unread.isEmpty
        ? null
        : (
            unread.length == 1
                ? 'The one you haven’t read'
                : read == 0
                ? 'A short one to start with'
                : 'The shortest you haven’t read',
            unread.first,
          );
  }
}

FrontBook _plain(String title, String author, [int? minutes, String? genre]) =>
    FrontBook(
      title,
      author,
      jacket: Jacket.missing,
      minutes: minutes ?? 420 + title.length * 37 % 610,
      genre: genre ?? 'Classics',
    );

final _saltRoad = _plain('The Salt Road', 'Mae Linden', 431, 'Mystery');
final _harbour = _plain('Harbour Lights', 'Mae Linden', 455, 'Mystery');
final _ferry = _plain('The Ferryman’s Year', 'Mae Linden', 72, 'Mystery');
final _brass = _plain('The Brass Hour', 'Mae Linden', 388, 'Mystery');
final _nightBell = _plain('Night Bell', 'Mae Linden', 402, 'Mystery');
final _letters = _plain('Letters from the Quay', 'Mae Linden', 214, 'Letters');

final harbourNovels =
    FrontSeries('The Harbour Novels', 'Mae Linden', 'Mystery', [
      const Volume(1, lastLight),
      const Volume(2, riverGate),
      Volume(3, _saltRoad),
      const Volume.missing(4),
      Volume(5, _harbour),
      Volume(null, _ferry),
    ]);
final brassHour = FrontSeries('The Clock Quarter', 'Mae Linden', 'Mystery', [
  Volume(1, _brass),
  Volume(2, _nightBell),
]);
const orchardBooks = FrontSeries('The Orchard Books', 'Ada Wren', 'Fiction', [
  Volume(1, orchard),
  Volume(2, nightOrchard),
  Volume.missing(3),
]);
final highPlaces = FrontSeries('High Places', 'Owen Beck', 'Adventure', [
  const Volume(1, altitude),
  Volume(2, _plain('The White Ridge', 'Owen Beck', 340, 'Adventure')),
]);
final lantern = FrontSeries('Lantern Street', 'Ruth Amory', 'Mystery', [
  const Volume.missing(1),
  Volume(2, _plain('The Second Key', 'Ruth Amory', 372, 'Mystery')),
  Volume(3, _plain('A Light in the Attic Room', 'Ruth Amory', 405, 'Mystery')),
  Volume(4, _plain('The Last Tenant', 'Ruth Amory', 391, 'Mystery')),
]);

List<FrontBook> _shelf(String author, List<String> titles) => [
  for (final title in titles) _plain(title, author),
];

FrontSeries _run(String name, String author, List<FrontBook> books) =>
    FrontSeries(name, author, 'Classics', [
      for (final (i, book) in books.indexed) Volume(i + 1, book),
    ]);

final _barset = _shelf('Anthony Trollope', const [
  'The Warden',
  'Barchester Towers',
  'Doctor Thorne',
  'Framley Parsonage',
  'The Small House at Allington',
  'The Last Chronicle of Barset',
]);
final _palliser = _shelf('Anthony Trollope', const [
  'Can You Forgive Her?',
  'Phineas Finn',
  'The Eustace Diamonds',
  'Phineas Redux',
  'The Prime Minister',
  'The Duke’s Children',
]);
final barsetshire = _run(
  'Chronicles of Barsetshire',
  'Anthony Trollope',
  _barset,
);
final palliser = _run('The Palliser Novels', 'Anthony Trollope', _palliser);

final trollope = FrontAuthor(
  'Anthony',
  'Trollope',
  [
    ..._barset,
    ..._palliser,
    ..._shelf('Anthony Trollope', const [
      'An Eye for an Eye',
      'An Old Man’s Love',
      'Ayala’s Angel',
      'Castle Richmond',
      'Cousin Henry',
      'Doctor Wortle’s School',
      'Harry Heathcote of Gangoil',
      'He Knew He Was Right',
      'Is He Popenjoy?',
      'John Caldigate',
      'Kept in the Dark',
      'La Vendée',
      'Lady Anna',
      'Linda Tressel',
      'Marion Fay',
      'Miss Mackenzie',
      'Mr. Scarborough’s Family',
      'Nina Balatka',
      'Orley Farm',
      'Rachel Ray',
      'Ralph the Heir',
      'Sir Harry Hotspur of Humblethwaite',
      'Tales of All Countries',
      'The American Senator',
      'The Belton Estate',
      'The Bertrams',
      'The Claverings',
      'The Fixed Period',
      'The Golden Lion of Granpere',
      'The Kellys and the O’Kellys',
      'The Landleaguers',
      'The Macdermots of Ballycloran',
      'The Struggles of Brown, Jones, and Robinson',
      'The Three Clerks',
      'The Vicar of Bullhampton',
      'The Way We Live Now',
    ]),
  ],
  series: [barsetshire, palliser],
);

final hardy = FrontAuthor(
  'Thomas',
  'Hardy',
  _shelf('Thomas Hardy', const [
    'A Pair of Blue Eyes',
    'Desperate Remedies',
    'Far from the Madding Crowd',
    'Jude the Obscure',
    'Tess of the d’Urbervilles',
    'The Mayor of Casterbridge',
    'The Return of the Native',
    'The Trumpet-Major',
    'The Woodlanders',
    'Two on a Tower',
    'Under the Greenwood Tree',
  ]),
);

final linden = FrontAuthor(
  'Mae',
  'Linden',
  [...harbourNovels.books, _brass, _nightBell, _letters],
  series: [harbourNovels, brassHour],
  shared: {_letters: 'with Cal West'},
);

final austen = FrontAuthor('Jane', 'Austen', [
  pride,
  _plain('Emma', 'Jane Austen', 960),
  _plain('Persuasion', 'Jane Austen', 510),
  _plain('Sense and Sensibility', 'Jane Austen', 720),
]);
const chopin = FrontAuthor('Kate', 'Chopin', [awakening]);
const wren = FrontAuthor(
  'Ada',
  'Wren',
  [orchard, nightOrchard],
  series: [orchardBooks],
);

final mostRead = [trollope, hardy, linden, austen];
const readingAuthors = [
  FrontAuthor('E. M.', 'Forster', [room]),
  FrontAuthor('Bram', 'Stoker', [dracula]),
];

final longName = FrontAuthor('Harriet Elizabeth', 'Beecher Stowe', [
  _plain('Uncle Tom’s Cabin', 'Harriet Elizabeth Beecher Stowe', 1080),
  _plain('The Minister’s Wooing', 'Harriet Elizabeth Beecher Stowe', 640),
  _plain('Oldtown Folks', 'Harriet Elizabeth Beecher Stowe', 900),
]);

FrontAuthor _one(String first, String last, String title) =>
    FrontAuthor(first, last, [_plain(title, '$first $last')]);

final shelfAuthors = [
  FrontAuthor('Louisa May', 'Alcott', [
    _plain('Little Women', 'Louisa May Alcott'),
    _plain('Little Men', 'Louisa May Alcott'),
  ]),
  austen,
  const FrontAuthor('Owen', 'Beck', [altitude, narrow]),
  _one('Charlotte', 'Brontë', 'Jane Eyre'),
  _one('Emily', 'Brontë', 'Wuthering Heights'),
  _one('Frances Hodgson', 'Burnett', 'The Secret Garden'),
  _one('Willa', 'Cather', 'My Ántonia'),
  chopin,
  _one('Wilkie', 'Collins', 'The Moonstone'),
  const FrontAuthor('Daniel', 'Defoe', [crusoe]),
  _one('Fyodor', 'Dostoyevsky', 'The Idiot'),
  const FrontAuthor('George', 'Eliot', [middlemarch]),
  const FrontAuthor('F. Scott', 'Fitzgerald', [gatsby]),
  const FrontAuthor('E. M.', 'Forster', [room]),
  const FrontAuthor('Elizabeth', 'Gaskell', [northSouth]),
  const FrontAuthor('Charlotte Perkins', 'Gilman', [wallpaper]),
  hardy,
  const FrontAuthor('Inez', 'Hart', [orchid]),
  linden,
  const FrontAuthor('', 'Virgil', [aeneid]),
  wren,
];

final shelfSeries = [
  _run('The Barchester Children', 'Ruth Amory', [afterRain, lemon]),
  barsetshire,
  brassHour,
  const FrontSeries('Coastlines', 'Cal West', 'Nature', [
    Volume(1, tides),
    Volume(2, fieldBook),
  ]),
  _run('Little Women', 'Louisa May Alcott', shelfAuthors.first.books),
  const FrontSeries('Long Summers', 'Edith Wharton', 'Classics', [
    Volume(1, gatsby),
    Volume(2, lighthouse),
  ]),
  palliser,
];

final openSeries = [harbourNovels, orchardBooks, highPlaces];

final groupBooks = <FrontBook>{
  for (final author in [
    ...mostRead,
    ...readingAuthors,
    ...shelfAuthors,
    longName,
  ])
    ...author.books,
  for (final series in [...openSeries, ...shelfSeries, lantern])
    ...series.books,
};
