import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook/block.dart';
import 'package:wordperch_playground/domain/notebook/journal.dart';
import 'package:wordperch_playground/domain/notebook/picture_words.dart';

void main() {
  test('a journal follows the chapters, and what has none comes last', () {
    final journal = Journal.fromJson({
      'book': 'b',
      'title': 'Tides',
      'pages': [
        {'id': 'late', 'title': 'Late', 'kind': 'idea', 'chapter': 9},
        {'id': 'none', 'title': 'No place', 'kind': 'page'},
        {'id': 'mara', 'title': 'Mara', 'kind': 'person', 'chapter': 1},
        {'id': 'two', 'title': 'Second', 'kind': 'idea', 'chapter': 3},
      ],
      'questions': [
        {'page': 'two', 'title': 'Second', 'block': 'q', 'text': 'Why?'},
      ],
      'scraps': [
        {
          'id': 's2',
          'kind': 'highlight',
          'quote': 'b',
          'chapter': 3,
          'href': 'c3',
          'start': 90,
          'end': 95,
          'createdAt': 1,
        },
        {
          'id': 's1',
          'kind': 'note',
          'text': 'a',
          'chapter': 3,
          'href': 'c3',
          'start': 4,
          'end': 9,
          'createdAt': 2,
        },
      ],
    });
    final thread = threadOf(journal, here: 6);
    expect(thread.people.single.id, 'mara');
    expect(thread.read.single.chapter, 3);
    expect(thread.read.single.questions.single.block, 'q');
    expect([for (final s in thread.read.single.scraps) s.id], ['s1', 's2']);
    expect(thread.later.single.pages.single.id, 'late');
    expect(thread.loose!.pages.single.id, 'none');
    expect(threadOf(journal).later, isEmpty);
  });

  test('words in a picture change; the book’s words and the rest don’t', () {
    const block = PageBlock(
      id: 'p',
      wire: 'picture',
      text: 'Mara trusts the map.',
      fields: {
        'surface': 's',
        'messages': [
          {
            'createSurface': {
              'surfaceId': 's',
              'dataModel': {
                'title': 'Who trusts what',
                'nodes': [
                  {'id': 'mara', 'name': 'Mara', 'line': 'Follows it'},
                  {'id': 'map', 'name': 'the map'},
                ],
                'links': [
                  {'from': 'mara', 'to': 'map', 'label': 'trusts'},
                ],
                'moments': [
                  {'quote': 'She folded it.', 'words': 'no'},
                ],
              },
            },
          },
        ],
      },
    );
    final words = pictureWords(block);
    expect(
      [for (final word in words) word.text],
      ['Who trusts what', 'Mara', 'Follows it', 'the map', 'trusts'],
    );
    final next = withPictureWords(block, {4: 'doubts', 1: 'Mara', 0: ' '});
    expect(pictureWords(next)[4].text, 'doubts');
    expect(pictureWords(next)[0].text, 'Who trusts what');
    expect(next.text, 'Mara doubts the map.');
    expect(next.changedFrom(block).keys, ['text', 'fields']);
    expect(pictureWords(block)[4].text, 'trusts');
  });

  test('a study card in the journal shows its words, not its tag', () {
    const card = Scrap({
      'id': 'card',
      'kind': 'note',
      'text': 'Who keeps it lit?\n\nJory does.\n\n#flashcard',
    });
    expect(card.text, 'Who keeps it lit?\nJory does.');
  });
}
