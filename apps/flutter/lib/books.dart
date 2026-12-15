import 'package:flutter/material.dart';

const passage =
    'Mara traced the tide lines on the map, counting the hours as her mother had taught her.';
const crossing =
    '$passage The ferry bell sounded twice. She folded the paper along its old crease and pressed it into his hand. Across the water a line of lamps appeared, one by one. Jory took the map and turned it toward the light. There, under the curve of the river, was a mark neither of them had seen before.';
const quote =
    'Jory was still at the gate. He had stayed long past his watch, though no one had asked him to.';
const question = 'Why did Mara trust Jory?';
const reply =
    'Jory stayed at the gate an hour past his watch. He could have left. Giving him the key was Mara’s way of showing that she noticed.';
const insight = 'Trust is what you do when nobody asks.';
const chapters = ['The promise', 'Night watch', 'At the gate', 'The crossing'];
const excerpts = [
  'She folded the map along its oldest crease.',
  'The ferry bell sounded twice in the fog.',
  quote,
  crossing,
];

class Book {
  const Book(
    this.title,
    this.author,
    this.genre,
    this.year,
    this.summary,
    this.line,
  );
  final String title, author, genre, summary, line;
  final int year;
}

const books = [
  Book(
    'The River Gate',
    'Mae Linden',
    'Mystery',
    2024,
    'At the last crossing before high tide, a mapmaker’s daughter must decide who can be trusted with a key.',
    crossing,
  ),
  Book(
    'The Last Light',
    'Mae Linden',
    'Mystery',
    2022,
    'When the lighthouse falls silent, a keeper returns to the island where her father disappeared.',
    'At first light, the lighthouse was a thin white mark against a sea of blue.',
  ),
  Book(
    'Orchard',
    'Ada Wren',
    'Fiction',
    2021,
    'A family returns to its abandoned orchard for one final harvest.',
    'The last pomegranate hung above the wall, just out of reach.',
  ),
  Book(
    'A World of Tides',
    'Cal West',
    'Natural history',
    2023,
    'From the pull of the Moon to the shape of a bay, discover how water sets the rhythm of life on shore.',
    'As the Moon pulls on the ocean, the level of the water changes.',
  ),
  Book(
    'The Orchid House',
    'Inez Hart',
    'Historical fiction',
    2020,
    'A botanist inherits a glasshouse and a collection of letters hidden in its walls.',
    'Inside the glasshouse, a single orchid opened.',
  ),
  Book(
    'After Rain',
    'Jo Park',
    'Romance',
    2025,
    'Two strangers on the last tram follow a trail of photographs through a rain-soaked city.',
    'From the tram, the towers dissolved into violet rain.',
  ),
  Book(
    'The Watchmaker',
    'R. L. Meyers',
    'Fantasy',
    2019,
    'A clock that stopped at midnight draws its maker into the secrets of an old neighbourhood.',
    'The brass dial turned to midnight, but the minute hand stayed still.',
  ),
  Book(
    'Night Orchard',
    'Ella Finch',
    'Fiction',
    2024,
    'Two sisters return to the orange groves to settle an inheritance before the fruit falls.',
    'Under a black sky, every orange seemed to hold a drop of sunlight.',
  ),
  Book(
    'Altitude',
    'Owen Beck',
    'Memoir',
    2021,
    'An expedition guide retraces the route of a forgotten expedition through the mountains.',
    'Beyond the ridge, the wind had erased every trace of the morning party.',
  ),
  Book(
    'Velvet Hours',
    'Simone March',
    'Romance',
    2023,
    'The last dance at a hotel by the river brings two old friends together.',
    'The last song began just as the clock struck twelve.',
  ),
  Book(
    'Signal Fire',
    'Mae Linden',
    'Mystery',
    2025,
    'A signal from the far shore sends a young engineer in search of a missing train.',
    'The tracks disappeared into a bright ribbon of light.',
  ),
];

class Note {
  Note(String name, String content, [this.book = 0])
    : title = TextEditingController(text: name),
      body = TextEditingController(text: content);
  final TextEditingController title, body;
  final int book;
  bool favorite = false;
  void dispose() {
    title.dispose();
    body.dispose();
  }
}

class Session {
  int book = 0, chapter = 3, word = 0, wpm = 350;
  bool marked = false;
  String prompt = question, answer = reply, model = 'Sonnet 5.5';
  int? contextBook = 0;
  final notes = [
    Note('A promise kept', insight)..favorite = true,
    Note(
      'A map that tells time',
      'Elin’s marks count the hours left before the crossing closes.',
    ),
    Note('The pull of the Moon', 'Compare this with Mara’s deadline.', 3),
    Note(
      'The silent lighthouse',
      'Why does losing the light bring her back?',
      1,
    ),
    Note('One last harvest', 'Every tree has its own memory.', 2),
    Note(
      'A signal across the bay',
      'The lamp and the lighthouse both mean home.',
      10,
    ),
  ];
  Session() {
    original = notes.first;
  }
  late final Note original;
  late Note selected = original;
  Note? _untitled;
  void draft() {
    if (_untitled == null ||
        _untitled!.body.text.isNotEmpty ||
        _untitled!.title.text.isNotEmpty) {
      create();
      _untitled = selected;
    } else {
      selected = _untitled!;
    }
  }

  Book get current => books[book];
  String get text => book == 0 ? excerpts[chapter] : current.line;
  void choose(int id, [int index = 3]) {
    if (book != id || chapter != index) {
      word = 0;
      marked = false;
    }
    book = id;
    chapter = index;
    contextBook = id;
  }

  void create([String name = '', String body = '']) {
    selected = Note(name, body, (contextBook ?? 0).clamp(0, books.length - 1));
    notes.insert(0, selected);
  }

  void dispose() {
    for (final note in notes) {
      note.dispose();
    }
  }
}
