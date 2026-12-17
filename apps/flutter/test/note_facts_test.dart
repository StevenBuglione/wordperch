import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/note_pins.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/data/notebook.dart';
import 'package:wordperch_playground/domain/note_facts.dart';
import 'package:wordperch_playground/reader/notebook_index.dart';
import 'reader_ui_test.dart' show fixture;
import 'queue_fixture.dart';

Json row(
  String id,
  String body, {
  String book = 'one',
  int chapter = 4,
  int start = 30,
  int time = 1,
  String quote = 'the moon',
  String kind = 'note',
}) => {
  'id': id,
  'body': body,
  'bookId': book,
  'bookTitle': 'Treasures',
  'title': 'A thought',
  'href': 'a#$start',
  'quote': quote,
  'chapter': 'Chapter $chapter',
  'kind': kind,
  'createdAt': time,
  'revision': 1,
};

void main() {
  test(
    'tag boundaries match Kotlin and filter exact terms with ordinary words',
    () {
      final long = 'x' * 41;
      final body =
          'sea #ÉTÉ #Été #water_5 #6b #book-end a#part &#234; #_hidden #$long';
      expect(noteTags(body).toList(), ['été', 'water_5', '6b', 'book-end']);
      final notes = NoteCatalog([row('a', body), row('b', '#ÉTÉS water')]);
      expect(notes.filter('moON   #Été').single.id, 'a');
      expect(notes.filter('#book'), isEmpty);
      expect(notes.filter('treasures #BOOK-end').single.id, 'a');
      expect(notes.byId['a']!.note['body'], body);
    },
  );
  test('typed headlines and display tags preserve stored markers', () {
    expect(
      NoteFacts(row('a', 'Why?  #read #chapter-9')).category,
      NoteCategory.question,
    );
    expect(
      NoteFacts(row('b', '“A stanza” #poem', kind: 'study')).category,
      NoteCategory.quote,
    );
    final card = NoteFacts(row('c', 'Question\n\nAnswer\n\n#flashcard'));
    expect(card.category, NoteCategory.question);
    expect(card.headline, 'Question');
    expect(card.entry.body, card.body);
    expect(NoteFacts(row('d', '', kind: 'highlight')).headline, 'the moon');
    expect(readingCopy('another #term stays #detached'), 'another #term stays');
  });
  test('recent and chapter sorts are stable and compare numeric anchors', () {
    final notes = NoteCatalog([
      row('ten', 'a', chapter: 10),
      row('two', 'b', chapter: 2, time: 2),
      row('first', 'c', chapter: 2, start: 5),
    ]);
    expect(notes.filter('').map((n) => n.id), ['two', 'ten', 'first']);
    expect(notes.filter('', order: NoteOrder.chapter).map((n) => n.id), [
      'first',
      'two',
      'ten',
    ]);
  });
  test('identical titles do not mix filters, pin state or exports', () async {
    final api = fixture(
      entries: [
        row('a', 'Thought one'),
        row('b', 'Thought two', book: 'two'),
      ],
    );
    final index = NotebookIndex(Notebook(Annotations(api, 'reader')));
    addTearDown(api.close);
    addTearDown(index.dispose);
    await index.load(all: true);
    expect(index.sources.map((s) => s.source), unorderedEquals(['one', 'two']));
    index.narrow(NoteFilter.all, 'two');
    expect(index.visible.single['id'], 'b');
    expect(index.exportBook, 'two');
    await index.togglePin('b');
    index.narrow(NoteFilter.pinned, null);
    expect(index.visible.single['id'], 'b');
    index.narrow(NoteFilter.pinned, 'one');
    expect(index.visible, isEmpty);
  });
  test(
    'pins merge with concurrent changes and remain scoped to owner and device',
    () async {
      final store = MemoryStore();
      const owner = 'https://example.test.reader.1';
      final a = NotePins(store, owner),
          b = NotePins(store, owner),
          tv = NotePins(store, 'https://example.test.display.1');
      store.data['notebook.pins.$owner'] = '["legacy"]';
      await a.load();
      expect(a.ids, {'legacy'});
      await b.toggle('new');
      await a.toggle('legacy');
      expect(store.data[a.key], '["new"]');
      await tv.load();
      expect(tv.ids, isEmpty);
      store.data[a.key] = 'corrupt';
      await expectLater(a.toggle('new'), throwsFormatException);
      expect(store.data[a.key], 'corrupt');
    },
  );
  test(
    'same-passage saved studies require the exact book, anchor and quote',
    () {
      final notes = NoteCatalog([
        row('a', 'A guess #shore'),
        row('b', 'Explanation\n\n#explanation'),
        row('c', 'A thought #shore', book: 'two'),
        row('d', 'A thought'),
        row('e', 'Recap\n\n#recap', quote: 'other'),
      ]);
      final a = notes.byId['a']!;
      expect(notes.onPassage(a).map((n) => n.id), ['b']);
      final more = notes.related(a);
      expect(more.first.note['id'], 'c');
      expect(more.first.reason, '#shore');
      expect(more.map((m) => m.note['id']), isNot(contains('b')));
    },
  );
  test('only actual topic tags can connect books', () {
    final notes = NoteCatalog([
      row('a', 'Shore\n\n#recap'),
      row('b', 'Shore\n\n#recap', book: 'other'),
    ]);
    expect(notes.related(notes.entries.first), isEmpty);
  });
}
