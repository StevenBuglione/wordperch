import 'package:appflowy_editor/appflowy_editor.dart' as af;
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/experiments/books.dart';
import 'package:wordperch_playground/experiments/features/notebook/journal.dart';
import 'package:wordperch_playground/ui/editor/paper.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late Session s;
  setUp(() {
    s = Session();
  });
  tearDown(() => s.dispose());
  test('search a heading, save a query, and combine library filters', () {
    final library = s.journal;
    expect(library.results, hasLength(246));
    expect(library.options(Facet.book), hasLength(24));
    library.search('hour after the bell');
    expect(library.results.single, s.original);
    library.save('Time');
    library.choose(Shelf.all);
    library.toggle(Facet.book, books[3].title);
    library.toggle(Facet.topic, 'Time');
    expect(library.results.first.book, 3);
    library.filter = library.saved['Time']!;
    expect(library.results.single, s.original);
  });
  test(
    'collection contains live references and bulk undo keeps earlier tags',
    () {
      final j = s.journal;
      final pair = [s.original, s.notes[2]];
      j.collect('Time', pair);
      j.choose(Shelf.group, 'Time');
      j.selected.addAll(pair);
      j.tag('Trust');
      expect(j.results.every((n) => n.tags.contains('Trust')), true);
      j.undoTag();
      expect(pair.last.tags, isNot(contains('Trust')));
      expect(s.original.tags, contains('Trust'));
      s.original.title.text = 'Chosen';
      expect(j.results.first.name, 'Chosen');
    },
  );
  test(
    'interruption, concurrent typing, selective apply, undo and history',
    () async {
      final page = s.original;
      final w = s.journal.writer(page)..start();
      final buffer = page.manuscript;
      buffer.caret(0);
      w.propose(
        'Make a section and add a question: The price of waiting',
        s.notes,
      );
      expect(w.pending, hasLength(2));
      await buffer.insert([
        Piece(BlockKind.paragraph, content: 'Written while listening'),
      ], at: 1);
      w.interrupt();
      w.propose('Just link A map that tells time', s.notes);
      w.apply();
      expect(buffer.content.parts[1].kind, BlockKind.link);
      await buffer.insert([
        Piece(BlockKind.paragraph, content: 'My final words'),
      ]);
      w.undo();
      expect(
        buffer.content.parts.map((p) => p.kind),
        isNot(contains(BlockKind.link)),
      );
      expect(page.body.text, contains('Written while listening'));
      expect(page.body.text, contains('My final words'));
      expect(w.turns.last, contains('Undid'));
      w.propose('Make a section and add a question: My heading', s.notes);
      w.pending.last.keep = false;
      w.apply();
      expect(page.body.text, contains('My heading'));
      expect(
        buffer.content.parts.map((p) => p.kind),
        isNot(contains(BlockKind.prompt)),
      );
      w.undo();
      expect(page.body.text, isNot(contains('My heading')));
    },
  );
  test('a stale or amended edit is never silently applied or undone', () async {
    final p = s.original;
    final w = s.journal.writer(p);
    final m = p.manuscript;
    m.caret(0);
    w.propose('Make a section: One', s.notes);
    await m.remove(0);
    w.apply();
    expect(w.warning, isNotNull);
    expect(p.body.text, isNot(contains('One')));
    w.propose('Make a section: Two', s.notes);
    w.apply();
    final node = m.nodes.firstWhere((n) => n.delta?.toPlainText() == 'Two');
    await m.apply(m.state.transaction..insertText(node, 3, ' plus one'));
    w.undo();
    expect(w.warning, isNotNull);
    expect(p.body.text, contains('Two plus one'));
  });
  test('public study never reads the private draft or shares its history', () {
    s.notes[1].body.text = 'Private changes';
    s.deck.save(s.original, 'My private question', 'Do not show');
    expect(s.tvDeck.due[1].answer, isNot(contains('Private changes')));
    expect(
      s.tvDeck.due.map((c) => c.question),
      isNot(contains('My private question')),
    );
    expect(s.tvDeck.due.first.page, isNot(same(s.original)));
    expect(s.tvDeck.due.last.page, isNot(same(s.original.links.first)));
    s.tvDeck.begin();
    s.tvDeck.rate(true);
    expect(s.deck.history, isEmpty);
  });
}
