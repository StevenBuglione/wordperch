enum Jacket {
  art,
  missing,
  page,
  clipArt,
  titlePage,
  printed,
  square,
  wide,
  tall,
}

enum Shelved { unread, reading, finished }

class FrontBook {
  const FrontBook(
    this.title,
    this.author, {
    this.art,
    this.jacket = Jacket.art,
    this.minutes = 300,
    this.left,
    this.percent = 0,
    this.genre = 'Fiction',
    this.state = Shelved.unread,
    this.rating,
    this.finishedOn,
  });
  final String? rating, finishedOn;
  final String title, author, genre;
  final String? art;
  final Jacket jacket;
  final int minutes, percent;
  final int? left;
  final Shelved state;
  bool get timed => minutes > 0;
  String get toGo =>
      timed ? '${spell(left ?? minutes)} left' : '$percent% read';
  String get standing => switch (state) {
    Shelved.finished => 'Finished',
    Shelved.reading => toGo,
    Shelved.unread => spell(minutes),
  };
}

String titleOrder(String title) =>
    title.replaceFirst(RegExp('^(The|An|A) '), '');

String spell(int minutes) => minutes == 0
    ? ''
    : minutes < 60
    ? '$minutes min'
    : minutes % 60 == 0
    ? '${minutes ~/ 60} hr'
    : '${minutes ~/ 60} hr ${minutes % 60} min';

const riverGate = FrontBook(
  'The River Gate',
  'Mae Linden',
  art: 'assets/river-gate.jpg',
  minutes: 402,
  left: 236,
  percent: 41,
  genre: 'Mystery',
  state: Shelved.reading,
);
const lastLight = FrontBook(
  'The Last Light',
  'Mae Linden',
  art: 'assets/library-review.jpg#0',
  genre: 'Mystery',
  state: Shelved.finished,
  rating: 'Loved',
  finishedOn: '2 December',
);
const orchard = FrontBook(
  'Orchard',
  'Ada Wren',
  art: 'assets/library-review.jpg#1',
  state: Shelved.finished,
);
const tides = FrontBook(
  'A World of Tides',
  'Cal West',
  art: 'assets/library-review.jpg#2',
  genre: 'Nature',
);
const orchid = FrontBook(
  'The Orchid House',
  'Inez Hart',
  art: 'assets/library-review.jpg#3',
  genre: 'Historical',
);
const afterRain = FrontBook(
  'After Rain',
  'Jo Park',
  art: 'assets/library-review.jpg#4',
  genre: 'Romance',
);
const watchmaker = FrontBook(
  'The Watchmaker',
  'R. L. Meyers',
  art: 'assets/library-review.jpg#5',
  genre: 'Fantasy',
);
const nightOrchard = FrontBook(
  'Night Orchard',
  'Ada Wren',
  art: 'assets/more-jackets.jpg#0',
  minutes: 370,
);
const altitude = FrontBook(
  'Altitude',
  'Owen Beck',
  art: 'assets/more-jackets.jpg#1',
  genre: 'Memoir',
  state: Shelved.finished,
);
const velvet = FrontBook(
  'Velvet Hours',
  'Simone March',
  art: 'assets/more-jackets.jpg#2',
  genre: 'Historical',
);
const blueRoom = FrontBook(
  'The Blue Room',
  'Lena Park',
  art: 'assets/more-jackets.jpg#3',
  minutes: 146,
  genre: 'Mystery',
);
const lemon = FrontBook(
  'Lemon Season',
  'Tess Mora',
  art: 'assets/more-jackets.jpg#4',
  jacket: Jacket.square,
  genre: 'Travel',
);
const thinAir = FrontBook(
  'Thin Air',
  'Neil Reid',
  art: 'assets/more-jackets.jpg#5',
  minutes: 171,
  genre: 'Thriller',
);
const dracula = FrontBook(
  'Dracula',
  'Bram Stoker',
  art: 'assets/welcome/dracula.jpg',
  minutes: 640,
  left: 318,
  percent: 50,
  genre: 'Classics',
  state: Shelved.reading,
);
const room = FrontBook(
  'A Room with a View',
  'E. M. Forster',
  art: 'assets/welcome/a-room-with-a-view.jpg',
  minutes: 268,
  left: 97,
  percent: 64,
  genre: 'Classics',
  state: Shelved.reading,
);
const callWild = FrontBook(
  'The Call of the Wild',
  'Jack London',
  art: 'assets/welcome/the-call-of-the-wild.jpg',
  minutes: 128,
  genre: 'Classics',
);
const timeMachine = FrontBook(
  'The Time Machine',
  'H. G. Wells',
  art: 'assets/welcome/the-time-machine.jpg',
  minutes: 130,
  genre: 'Classics',
);
const innocence = FrontBook(
  'The Age of Innocence',
  'Edith Wharton',
  art: 'assets/welcome/the-age-of-innocence.jpg',
  minutes: 410,
  genre: 'Classics',
);
const northSouth = FrontBook(
  'North and South',
  'Elizabeth Gaskell',
  art: 'assets/welcome/north-and-south.jpg',
  minutes: 730,
  genre: 'Classics',
);
const moby = FrontBook(
  'Moby Dick',
  'Herman Melville',
  art: 'assets/welcome/moby-dick.jpg',
  minutes: 840,
  genre: 'Classics',
);
const pride = FrontBook(
  'Pride and Prejudice',
  'Jane Austen',
  art: 'assets/welcome/pride-and-prejudice.jpg',
  minutes: 490,
  genre: 'Classics',
  state: Shelved.finished,
);
const lighthouse = FrontBook(
  'To the Lighthouse',
  'Virginia Woolf',
  art: 'assets/welcome/to-the-lighthouse.jpg',
  genre: 'Classics',
  state: Shelved.finished,
);
const gatsby = FrontBook(
  'The Great Gatsby',
  'F. Scott Fitzgerald',
  art: 'assets/welcome/the-great-gatsby.jpg',
  minutes: 190,
  genre: 'Classics',
  state: Shelved.finished,
);
const awakening = FrontBook(
  'The Awakening',
  'Kate Chopin',
  art: 'assets/welcome/the-awakening.jpg',
  minutes: 200,
  genre: 'Classics',
);
const dorian = FrontBook(
  'The Picture of Dorian Gray',
  'Oscar Wilde',
  art: 'assets/welcome/the-picture-of-dorian-gray.jpg',
  minutes: 315,
  genre: 'Classics',
);
const wallpaper = FrontBook(
  'The Yellow Wallpaper',
  'Charlotte Perkins Gilman',
  jacket: Jacket.page,
  minutes: 24,
  genre: 'Classics',
);
const aeneid = FrontBook(
  'The Aeneid',
  'Virgil',
  jacket: Jacket.clipArt,
  minutes: 520,
  genre: 'Poetry',
);
const crusoe = FrontBook(
  'The Life and Strange Surprizing Adventures of Robinson Crusoe, of York, Mariner',
  'Daniel Defoe',
  jacket: Jacket.missing,
  minutes: 486,
  genre: 'Classics',
);
const middlemarch = FrontBook(
  'Middlemarch',
  'George Eliot',
  jacket: Jacket.titlePage,
  minutes: 1270,
  genre: 'Classics',
);
const fieldBook = FrontBook(
  'A Field Book of Shore Birds',
  'Cal West',
  art: 'assets/library-review.jpg#2',
  jacket: Jacket.wide,
  genre: 'Nature',
);
const narrow = FrontBook(
  'Walks Above the Snow Line',
  'Owen Beck',
  art: 'assets/more-jackets.jpg#1',
  jacket: Jacket.tall,
  genre: 'Travel',
);

const frontBooks = [
  riverGate,
  blueRoom,
  aeneid,
  tides,
  lemon,
  crusoe,
  dracula,
  middlemarch,
  nightOrchard,
  watchmaker,
  fieldBook,
  velvet,
  thinAir,
  narrow,
  room,
  wallpaper,
  orchid,
  callWild,
  afterRain,
  innocence,
  lastLight,
  timeMachine,
  orchard,
  northSouth,
  altitude,
  moby,
  pride,
  lighthouse,
  gatsby,
  awakening,
  dorian,
];

const borrowers = [
  FrontBook('Meditations', 'Marcus Aurelius', jacket: Jacket.clipArt),
  FrontBook('The Prince', 'Niccolò Machiavelli', jacket: Jacket.clipArt),
  FrontBook('Candide', 'Voltaire', jacket: Jacket.clipArt),
];
