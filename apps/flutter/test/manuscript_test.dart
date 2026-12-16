import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/features/notebook/manuscript.dart';
import 'package:wordperch_playground/features/notebook/paper.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late TextEditingController plain;
  late Manuscript m;
  setUp(() {
    plain = TextEditingController(text: 'One\nTwo\nThree');
    m = Manuscript(plain);
  });
  tearDown(() {
    m.dispose();
    plain.dispose();
  });
  test('selection crosses paragraphs and exports portable marks', () async {
    m.select(0, 1);
    await m.mark('bold');
    final p = Paper.decode(m.content.encode());
    expect(p.plain, 'One\nTwo\nThree');
    expect(p.parts.first.runs.first['marks'], {'bold': true});
    expect(p.parts[1].runs.first['marks'], {'bold': true});
    expect(p.parts[2].runs, isEmpty);
    m.undo();
    expect(m.content.parts.first.runs, isEmpty);
    m.redo();
    expect(m.content.parts.first.runs, isNotEmpty);
  });
  test(
    'insert, update and undo a reading block, then change plain prose',
    () async {
      await m.insert([
        Piece(BlockKind.passage, content: 'Excerpt', meta: {'chapter': 3}),
      ], at: 1);
      expect(plain.text, 'One\nExcerpt\nTwo\nThree');
      await m.update(
        1,
        Piece(BlockKind.passage, content: 'Quote', meta: {'chapter': 1}),
      );
      expect(plain.text, contains('Quote'));
      m.undo();
      expect(m.content.parts[1].meta['chapter'], 3);
      plain.text = 'New\nExcerpt\nAgain';
      expect(m.content.parts.map((p) => p.content), [
        'New',
        'Excerpt',
        'Again',
      ]);
      expect(m.content.parts[1].kind, BlockKind.passage);
      await m.remove(1);
      expect(plain.text, 'New\nAgain');
    },
  );
  test('block order and prose survive move, undo, redo', () async {
    await m.move(1, 1);
    expect(plain.text, 'One\nThree\nTwo');
    m.undo();
    expect(plain.text, 'One\nTwo\nThree');
    m.redo();
    expect(plain.text, 'One\nThree\nTwo');
  });
  test('unknown embedded answer falls back to readable text', () {
    expect(
      Piece.fromJson({'kind': 'future', 'text': 'A clue'}).plain,
      'A clue',
    );
  });
}
