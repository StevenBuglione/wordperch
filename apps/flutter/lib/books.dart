import 'features/notebook/study_deck.dart';
import 'features/notebook/journal.dart';
import 'features/notebook/paper.dart';
import 'catalog/research_shelf.dart';
import 'features/ask/exchange.dart';
import 'features/ideas/discovery.dart';
import 'features/notebook/note.dart';
export 'features/notebook/note.dart';
import 'features/study/practice_session.dart';
import 'catalog/samples.dart';
import 'features/library/catalog_index.dart';
import 'features/library/reading_list.dart';
import 'features/library/recall.dart';
import 'features/library/search_model.dart';
export 'catalog/samples.dart' show chapters;
import 'domain/book.dart';
import 'catalog/sample_books.dart';
export 'domain/book.dart';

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
final excerpts = [
  'The harbour woke before the first bell.',
  moments.first.passage,
  'At low water the channel narrowed to a ribbon of light.',

  'She folded the map along its oldest crease.',
  'The ferry bell sounded twice in the fog.',
  quote,
  crossing,
];

final books = sampleBooks;

class Session {
  int book = 0, wpm = 350;
  final discoveries = <SavedDiscovery>[];
  final quiz = QuizSession();
  final reading = ReadingList.sample(books);
  late final catalog = CatalogIndex(books, recordings, [
    ...recentBooks,
    for (int i = 13; i < books.length; i++) i,
  ]);
  late final recall = Recall(catalog, reading);
  final _search = <bool, SearchModel>{};
  SearchModel search(bool tv) => _search.putIfAbsent(
    tv,
    () => SearchModel(
      recall,
      shared: tv,
      notes: tv
          ? null
          : () => [
              for (final n in notes)
                (title: n.title.text, text: n.body.text, book: n.book),
            ],
    ),
  );
  int get chapter => reading.at(book).chapter;
  int get word => reading.at(book).word;
  set word(int value) => reading.record(book, (chapter: chapter, word: value));
  bool get marked =>
      reading.bookmarks.contains((id: book, position: reading.at(book)));
  set marked(bool value) {
    final key = (id: book, position: reading.at(book));
    if (value) {
      reading.bookmarks.add(key);
    } else {
      reading.bookmarks.remove(key);
    }
  }

  int? _pendingChapter;
  void begin() {
    reading.begin(book, chapter: _pendingChapter);
    _pendingChapter = null;
  }

  String prompt = question, answer = reply, model = 'Sonnet 5.5';
  ReadingScope scope = ReadingScope.from(0);
  int? get contextBook => scope.book;
  set contextBook(int? value) => scope = ReadingScope.from(value);
  final notes = [
    Note('A promise kept', insight, 0, 6, quote)..favorite = true,
    Note(
      'A map that tells time',
      'Elin’s marks count the hours left before the crossing closes.',
      0,
      7,
      passage,
    ),
    Note(
      'The pull of the Moon',
      'Compare this with Mara’s deadline.',
      3,
      1,
      books[3].line,
    ),
    Note(
      'The silent lighthouse',
      'Why does losing the light bring her back?',
      1,
      1,
      books[1].line,
    ),
    Note(
      'One last harvest',
      'Every tree has a memory. Which one will the family keep?',
      2,
      1,
      books[2].line,
    ),
    Note(
      'The last tram',
      'A photograph is another kind of map.',
      5,
      1,
      books[5].line,
    ),
  ];
  late final deck = StudyDeck(original, original.links.first);
  // The TV must never read the editor's drafts, even after a source or
  // backlink is changed. Give it the same independent samples as publicPrompt.
  final _publicSamples = [
    Note('A promise kept', '', 0, 6, quote),
    Note('A map that tells time', '', 0, 7, passage),
  ];
  late final tvDeck = StudyDeck(
    _publicSamples.first,
    _publicSamples.last,
    shared: true,
  );
  late final Journal journal = Journal(books, notes..addAll(researchShelf()));
  Session() {
    original = notes.first;
    original.tags.add('Trust');
    original.links.add(notes[1]);
    original.seed(
      Paper([
        Piece(BlockKind.paragraph, content: insight),
        Piece(
          BlockKind.heading,
          content: 'An hour after the bell',
          meta: {'level': 2},
        ),
        Piece(
          BlockKind.paragraph,
          content:
              'I thought the key was the important part. Reading it again, I keep coming back to the hour Jory could have spent anywhere else.',
        ),
      ]),
    );
    notes[1].links.add(notes[2]);
    for (final (i, topic) in [
      'Time',
      'Time',
      'Home',
      'Home',
      'Memory',
    ].indexed) {
      notes[i + 1].tags.add(topic);
    }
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
  void choose(int id, [int? index]) {
    book = id;
    _pendingChapter = index;
    contextBook = id;
  }

  void create([String name = '', String body = '']) {
    selected = Note(name, body, (contextBook ?? 0).clamp(0, books.length - 1));
    selected.inbox = name.isEmpty;
    notes.insert(0, selected);
  }

  void dispose() {
    for (final m in _search.values) {
      m.dispose();
    }
    quiz.dispose();
    reading.dispose();
    for (final note in [...notes, ..._publicSamples]) {
      note.dispose();
    }
  }
}
