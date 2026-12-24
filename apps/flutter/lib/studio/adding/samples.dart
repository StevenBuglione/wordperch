import 'package:material_ui/material_ui.dart';

import '../front/books.dart';
import '../front/groups.dart';
import '../front/jackets.dart';
import 'arrival.dart';
import 'scenes.dart';
import 'set_cover.dart';
import 'wallpaper_scenes.dart';

FrontBook _bare(String title, String author, [int minutes = 300]) =>
    FrontBook(title, author, jacket: Jacket.missing, minutes: minutes);

final crossing = _bare('The Winter Crossing', 'Mae Linden', 418);
final crossingBare = _bare('The Winter Crossing', 'Mae Linden', 418);
final poemsBare = _bare('Poems', '', 95);
final dickinson = _bare('Poems', 'Emily Dickinson', 95);
final yeats = _bare('Poems', 'W. B. Yeats', 140);
final wilde = _bare('Poems', 'Oscar Wilde', 120);
final glassQuay = _bare('The Glass Quay', 'Mae Linden', 402);
final smallHours = _bare('Small Hours', 'J. Park', 260);
final idiot = _bare('The Idiot', 'Fyodor Dostoyevsky', 1410);
final ledger = _bare('household_ledger_v3', '', 60);
final henley = _bare('Poems', 'W. E. Henley', 130);
final owen = _bare('Poems', 'Wilfred Owen', 80);
final seeger = _bare('Poems', 'Alan Seeger', 140);
final lowWater = _bare('Low Water', 'Joan Parkes', 290);
final locked = _bare('Harbour Watch', '', 0);
final paperTorn = _bare('The Yellow Wallpaper', 'Charlotte Perkins Gilman');
final paperWindow = _bare('The Yellow Wallpaper', 'Charlotte Perkins Gilman');
final paperVines = _bare('The Yellow Wallpaper', 'Charlotte Perkins Gilman');
final paperRoom = _bare('The Yellow Wallpaper', 'Charlotte Perkins Gilman');

final harbourWhole =
    FrontSeries(harbourNovels.name, harbourNovels.author, harbourNovels.genre, [
      for (final volume in harbourNovels.volumes)
        volume.number == 4 ? Volume(4, crossing) : volume,
    ], years: harbourNovels.years);

const _cream = Color(0xfff6e6c4);

final settings = <FrontBook, CoverSetting>{
  crossing: const CoverSetting(
    winterCrossing,
    Color(0xffffcf7e),
    lettering: Lettering.capitals,
    size: 55,
    top: 48,
    across: 390,
    foot: 224,
    footInk: _cream,
  ),
  dickinson: const CoverSetting(
    meadow,
    Color(0xff2c2418),
    size: 104,
    top: 66,
    foot: 184,
  ),
  yeats: const CoverSetting(
    tower,
    Color(0xfff3e7b3),
    size: 96,
    top: 50,
    foot: 590,
  ),
  wilde: const CoverSetting(
    peacock,
    Color(0xffe9c87a),
    size: 100,
    top: 60,
    foot: 180,
  ),
  paperTorn: const CoverSetting(
    tornPaper,
    Color(0xff3a2509),
    size: 62,
    top: 150,
    across: 320,
    foot: 296,
  ),
  paperWindow: const CoverSetting(
    barredWindow,
    Color(0xffffd977),
    size: 58,
    top: 34,
    across: 390,
    foot: 594,
    footInk: _cream,
  ),
  paperVines: const CoverSetting(
    creepingVines,
    Color(0xffffdf8c),
    size: 54,
    top: 240,
    across: 270,
    foot: 366,
  ),
  paperRoom: const CoverSetting(
    yellowRoom,
    Color(0xff2a1608),
    lettering: Lettering.bold,
    size: 62,
    top: 48,
    across: 360,
    foot: 592,
    footInk: _cream,
  ),
};

const cloths = <String, int>{
  'The Winter Crossing': 2,
  'Poems': 5,
  'The Glass Quay': 0,
  'Small Hours': 3,
  'The Idiot': 1,
  'household_ledger_v3': 6,
};
final _found = {henley: 0, owen: 4, seeger: 3, lowWater: 6};

Future<Jackets> addingJackets() async {
  final all = await Jackets.load();
  for (final MapEntry(key: book, value: setting) in settings.entries) {
    await all.put(book, await setting.print(book));
  }
  for (final book in [
    crossingBare,
    poemsBare,
    glassQuay,
    smallHours,
    idiot,
    ledger,
  ]) {
    all.bind(book, cloths[book.title]!);
  }
  _found.forEach(all.bind);
  return all;
}

const sending = Arrival(
  Coming.sending,
  file: 'linden_harbour4_FINAL.epub',
  part: .62,
  weight: '1.5 of 2.4 MB',
);
final checked = Arrival(
  Coming.added,
  file: 'linden_harbour4_FINAL.epub',
  book: crossingBare,
  told: const Told('On your shelf. Looking for its cover.'),
);
final joined = Arrival(
  Coming.added,
  file: 'linden_harbour4_FINAL.epub',
  book: crossing,
  told: const Told('Added to ', 'The Harbour Novels', ', book 4'),
  undo: true,
);
final joinedPrivately = Arrival(
  Coming.added,
  file: 'linden_harbour4_FINAL.epub',
  book: crossing,
  told: const Told('Added to ', 'The Harbour Novels', ', book 4'),
  undo: true,
  onlyYou: true,
);

final respelt = Arrival(
  Coming.added,
  file: 'idiot.epub',
  book: idiot,
  told: const Told('Added to your books by ', 'Fyodor Dostoyevsky'),
  undo: true,
);
const edition = Arrival(
  Coming.added,
  file: 'blue-room.pdf',
  book: blueRoom,
  told: Told('You have this book. The PDF is now with it.'),
  undo: true,
);
const already = Arrival(
  Coming.added,
  file: 'dracula.epub',
  book: dracula,
  told: Told('Already on your shelf. Nothing was added.'),
);
final unknown = Arrival(
  Coming.added,
  file: 'household_ledger_v3.pdf',
  book: ledger,
  told: const Told('On your shelf. Nothing more was found about it.'),
  elsewhere: true,
);
final unknownToReader = Arrival(
  Coming.added,
  file: 'household_ledger_v3.pdf',
  book: ledger,
  told: const Told('On your shelf. Nothing more was found about it.'),
  onlyYou: true,
);
const waiting = Arrival(
  Coming.paused,
  file: 'collected-letters.pdf',
  part: .38,
  weight: '14 of 37 MB',
  told: Told('Your server is out of reach. This goes on by itself.'),
);
const shopLocked = Arrival(
  Coming.failed,
  file: 'harbour_watch.epub',
  told: Told(
    'Locked by the shop that sold it. Only the shop’s own app can open it.',
  ),
);
const damaged = Arrival(
  Coming.failed,
  file: 'atlas-of-winds.pdf',
  told: Told('The file is damaged. Download it again, then add it again.'),
);
const full = Arrival(
  Coming.failed,
  file: 'sea-charts.cbz',
  told: Told('Your server has no room left.'),
  again: true,
);

final whichBook = Arrival(
  Coming.asking,
  file: 'poems.epub',
  book: poemsBare,
  question: Question(
    About.book,
    'Which book is this?',
    'The file only says “Poems”. ChatGPT’s guess is Yeats.',
    [
      Choice('W. B. Yeats', '1895', [yeats]),
      Choice('Emily Dickinson', '1890', [dickinson]),
      Choice('Oscar Wilde', '1881', [wilde]),
    ],
    typed: 'Poems',
    found: [
      Choice('W. E. Henley', '1898, from Open Library', [henley]),
      Choice('Wilfred Owen', '1920, from Open Library', [owen]),
      Choice('Alan Seeger', '1916, from County Libraries', [seeger]),
    ],
  ),
);
final whichSeries = Arrival(
  Coming.asking,
  file: 'glass_quay.epub',
  book: glassQuay,
  question: Question(
    About.series,
    'Where does it belong?',
    'The Glass Quay, by Mae Linden',
    [
      Choice('The Harbour Novels', 'As book 6', harbourNovels.front),
      Choice('The Clock Quarter', 'As book 3', brassHour.front),
    ],
  ),
);
final whichAuthor = Arrival(
  Coming.asking,
  file: 'small-hours.epub',
  book: smallHours,
  question: Question(
    About.author,
    'Is J. Park one of these?',
    'You have two writers it could be.',
    [
      const Choice('Jo Park', 'After Rain', [afterRain]),
      const Choice('Lena Park', 'The Blue Room', [blueRoom]),
    ],
    typed: 'J. Park',
    found: [
      Choice('Joan Parkes', '1 book', [lowWater]),
    ],
  ),
);
final answered = Arrival(
  Coming.added,
  file: 'poems.epub',
  book: yeats,
  told: const Told('Its cover and details are in.'),
  undo: true,
);
