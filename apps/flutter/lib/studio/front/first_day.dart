import 'books.dart';
import 'groups.dart';

List<FrontBook> _found(
  String author,
  List<String> titles, {
  List<int> finished = const [],
  int? reading,
}) => [
  for (final (i, title) in titles.indexed)
    FrontBook(
      title,
      author,
      jacket: i.isEven ? Jacket.printed : Jacket.missing,
      minutes: 0,
      percent: i == reading ? 37 : 0,
      genre: '',
      state: i == reading
          ? Shelved.reading
          : finished.contains(i)
          ? Shelved.finished
          : Shelved.unread,
    ),
];

FrontSeries _set(
  String name,
  List<FrontBook> books, {
  bool numbered = true,
  int from = 1,
}) => FrontSeries(name, books.first.author, '', [
  if (from == 2) const Volume.missing(1),
  for (final (i, book) in books.indexed)
    Volume(numbered ? i + from : null, book),
], language: '');

const _doyle = 'Arthur Conan Doyle';
final _holmes = _found(
  _doyle,
  const [
    'A Study in Scarlet',
    'The Sign of the Four',
    'The Adventures of Sherlock Holmes',
    'The Memoirs of Sherlock Holmes',
    'The Hound of the Baskervilles',
    'The Return of Sherlock Holmes',
    'The Valley of Fear',
    'His Last Bow',
  ],
  finished: const [0, 1],
  reading: 2,
);
final sherlock = _set('Sherlock Holmes', _holmes);
final doyle = FrontAuthor.as(
  _doyle,
  [
    ..._holmes,
    ..._found(_doyle, const [
      'Micah Clarke',
      'Rodney Stone',
      'Sir Nigel',
      'The Great Shadow',
      'The Lost World',
      'The Poison Belt',
      'The Refugees',
      'The White Company',
      'Uncle Bernac',
    ]),
  ],
  series: [sherlock],
);
final dickens = FrontAuthor.as(
  'Charles Dickens',
  _found('Charles Dickens', const [
    'A Christmas Carol',
    'A Tale of Two Cities',
    'Barnaby Rudge',
    'Bleak House',
    'David Copperfield',
    'Dombey and Son',
    'Great Expectations',
    'Hard Times',
    'Little Dorrit',
    'Martin Chuzzlewit',
    'Nicholas Nickleby',
    'Oliver Twist',
    'Our Mutual Friend',
    'The Pickwick Papers',
  ]),
);

final _oz = _found('L. Frank Baum', const [
  'The Wonderful Wizard of Oz',
  'The Marvelous Land of Oz',
  'Ozma of Oz',
  'Dorothy and the Wizard in Oz',
  'The Road to Oz',
  'The Emerald City of Oz',
  'The Patchwork Girl of Oz',
  'Tik-Tok of Oz',
]);
final oz = _set('The Oz Books', _oz);
final _leather = _found('James Fenimore Cooper', const [
  'The Deerslayer',
  'The Last of the Mohicans',
  'The Pathfinder',
  'The Pioneers',
  'The Prairie',
]);
final leatherstocking = _set(
  'The Leatherstocking Tales',
  _leather,
  numbered: false,
);
final _march = _found('Louisa May Alcott', const ['Little Men', 'Jo’s Boys']);
final marches = _set('The March Family', _march, from: 2);

FrontAuthor _one(String name, String title, {bool pictured = false}) =>
    FrontAuthor.as(name, [
      FrontBook(
        title,
        name,
        jacket: pictured ? Jacket.printed : Jacket.missing,
        minutes: 0,
        genre: '',
      ),
    ]);

final wilkie = _one('Wilkie Collins', 'The Woman in White');

final firstDay = FrontShelf(
  people: [
    FrontAuthor.as('Louisa May Alcott', _march, series: [marches]),
    _one('Ambrose Bierce', 'Can Such Things Be?', pictured: true),
    _one('Charlotte Brontë', 'Villette'),
    FrontAuthor.as('L. Frank Baum', _oz, series: [oz]),
    wilkie,
    FrontAuthor.as(
      'James Fenimore Cooper',
      _leather,
      series: [leatherstocking],
    ),
    dickens,
    doyle,
    _one('Fyodor Dostoyevsky', 'The Brothers Karamazov', pictured: true),
    _one('Alexandre Dumas', 'The Count of Monte Cristo'),
    _one('George Gissing', 'New Grub Street'),
    _one('Homer', 'The Odyssey', pictured: true),
    _one('Victor Hugo', 'Les Misérables'),
    _one('Henry James', 'The Turn of the Screw', pictured: true),
    _one('Karl Marx & Friedrich Engels', 'The Communist Manifesto'),
    _one('Edgar Allan Poe', 'The Fall of the House of Usher', pictured: true),
    _one('Christina Rossetti', 'Goblin Market', pictured: true),
    _one('Mary Shelley', 'Frankenstein'),
    _one('Robert Louis Stevenson', 'Treasure Island', pictured: true),
    _one('Jonathan Swift', 'Gulliver’s Travels'),
    _one('Sojourner Truth', 'Narrative of Sojourner Truth', pictured: true),
    _one('Voltaire', 'Candide'),
  ],
  reading: [doyle],
  many: [dickens],
  series: [leatherstocking, marches, oz, sherlock],
  open: [sherlock],
  authors: 22,
);
