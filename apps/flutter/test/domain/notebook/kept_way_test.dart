import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook/kept_way.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';
import 'package:wordperch_playground/domain/notebook/page_sheet.dart';
import 'package:wordperch_playground/domain/notebook_visuals/note_sheet.dart';
import 'package:wordperch_playground/domain/wire_values.dart' show Json;

Json block(String id, String text, {String kind = 'paragraph', Json? fields}) =>
    {
      'id': id,
      'kind': kind,
      'text': text,
      'fields': fields ?? <String, dynamic>{},
    };

Json page(List<Json> blocks, {String layout = 'plain', String? shownAs}) => {
  'page': {'id': 'mara', 'title': 'Mara', 'book': 'lantern', 'layout': layout},
  'blocks': blocks,
  'shownAs': ?shownAs,
};

final notes = [
  block('h', 'At the harbor', kind: 'heading'),
  block('a', 'Mara waits.', fields: {'chapter': 2}),
  block('b', 'She lies.', fields: {'cue': 'Is she honest?', 'name': 'A lie'}),
  block('q', 'Who has the key?', kind: 'prompt'),
  block('r', 'Why wait?', kind: 'prompt', fields: {'answer': 'For Elio.'}),
  block('d', '', kind: 'divider'),
  block('e', ''),
];

void main() {
  test('every note keeps its words in a drawn page, and nothing is lost', () {
    final read = NotePage.fromJson(page(notes));
    final sheet = pageSheet(
      read,
      place: (chapter, _) => chapter == null ? null : 'Chapter $chapter',
    );
    expect(sheet.points, const [
      SheetPoint(
        'a',
        'Mara waits.',
        heading: 'At the harbor',
        place: 'Chapter 2',
      ),
      SheetPoint(
        'b',
        'She lies.',
        question: 'Is she honest?',
        heading: 'A lie',
      ),
      SheetPoint('r', 'For Elio.', question: 'Why wait?'),
    ]);
    expect(sheet.points.first.beside, 'Chapter 2');
    expect(besideSheet(read), [3], reason: 'the open question stays');
  });

  test('neighbors from one chapter name it once', () {
    Json from(String id, int chapter, {String? cue}) =>
        block(id, id, fields: {'chapter': chapter, 'cue': ?cue});
    final read = NotePage.fromJson(
      page([
        from('a', 1),
        from('b', 1),
        from('c', 2),
        from('d', 2, cue: 'Why?'),
        from('e', 2),
      ]),
    );
    final sheet = pageSheet(read, place: (chapter, _) => chapter?.toString());
    expect(
      [for (final point in sheet.points) point.beside],
      ['1', null, '2', 'Why?', '2'],
    );
  });

  test('a page is drawn the chosen way unless it has its own or no notes', () {
    SheetLayout? drawn(Json json) => drawnAs(NotePage.fromJson(json));
    expect(drawn(page(notes)), isNull);
    expect(drawn(page(notes, shownAs: 'cards')), SheetLayout.cards);
    expect(
      drawn(page(notes, layout: 'questions', shownAs: 'cards')),
      SheetLayout.questions,
    );
    expect(drawn(page(notes, shownAs: 'a-newer-one')), isNull);
    expect(drawn(page([block('e', '')], shownAs: 'cards')), isNull);
    final many = [for (var i = 0; i <= 120; i++) block('$i', 'Line $i')];
    expect(drawn(page(many, shownAs: 'cards')), isNull);
    final kept = NotePage.fromJson(page(notes, shownAs: 'cards'));
    expect(drawnAs(NotePage.fromJson(kept.toJson())), SheetLayout.cards);
    expect(drawnAs(kept.copy(blocks: kept.blocks)), SheetLayout.cards);
  });

  test('a rule is offered on a page only where it is followed', () {
    KeptWay way({bool able = true}) => KeptWay.fromJson({
      'layout': 'plain',
      'page': page(notes),
      if (able) 'canTry': true,
      'rules': [
        {'id': 'all', 'words': 'Keep it short', 'author': 'reader'},
        {'id': 'here', 'words': 'Skip food', 'book': 'lantern'},
        {'id': 'other', 'words': 'Skip rain', 'book': 'tides'},
        {
          'id': 'older',
          'words': 'Write a lot',
          'setAsideBy': {'rule': 'all', 'words': 'Keep it short'},
        },
      ],
    });
    final now = way();
    expect(
      [for (final rule in now.rules) now.canShow(rule.id)],
      [true, true, false, false],
    );
    expect(way(able: false).canShow('all'), isFalse);
    expect(now.canShow('gone'), isFalse);
  });

  test('the model is asked only when a layout has nothing to show', () {
    KeptWay way(List<Json> blocks) => KeptWay.fromJson({
      'layout': 'plain',
      'rules': <Json>[],
      'page': page(blocks),
      'canTry': true,
    });
    final bare = way([block('a', 'Mara waits.'), block('b', 'She lies.')]);
    expect(bare.lacks(SheetLayout.kept), isFalse);
    expect(bare.lacks(SheetLayout.questions), isTrue);
    expect(bare.lacks(SheetLayout.cards), isTrue);
    expect(way(notes).lacks(SheetLayout.questions), isFalse);
    expect(const KeptWay(canTry: true).lacks(SheetLayout.cards), isFalse);
  });

  test(
    'a rule the agent wrote down is noticed when it is the only new one',
    () {
      KeptWay way(List<String> ids) => KeptWay(
        rules: [for (final id in ids) KeptRule(id: id, words: id)],
      );
      expect(way(['a', 'b']).cameAfter(way(['a']))?.id, 'b');
      expect(way(['a']).cameAfter(way(['a', 'b'])), isNull);
      expect(way(['a', 'b', 'c']).cameAfter(way(['a'])), isNull);
    },
  );
}
