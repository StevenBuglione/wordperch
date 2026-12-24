import 'package:flutter_test/flutter_test.dart';
import 'package:markdown/markdown.dart' as md;
import 'package:wordperch_playground/domain/answer_source.dart';
import 'package:wordperch_playground/domain/answer_words.dart';

String seen(String source) =>
    md.Document(extensionSet: md.ExtensionSet.gitHubFlavored, encodeHtml: false)
        .parse(source)
        .map((node) => node.textContent)
        .join(' ')
        .replaceAll(citationMarks, '')
        .replaceAll(RegExp(r'\s+'), ' ')
        .trim();

const _answer =
    '## A map that\'s wrong\n\n'
    'Mara goes **down to the crossing** with *her* key [1, 2]. See '
    '[the tide mill](https://example.org/mill) and `mark 7` too.\n\n'
    '1. **The corner.** It is blank [3]\n'
    '2. The bridge is *missing*\n\n'
    '- One\n'
    '- Two **steps** down\n\n'
    'It takes 3 * 4 days, and that is all.';

void main() {
  test('an arriving answer never shows a half received mark', () {
    final whole = seen(_answer);
    for (var end = 1; end <= _answer.length; end++) {
      final now = seen(settledMarks(_answer.substring(0, end)));
      expect(
        whole.startsWith(now),
        isTrue,
        reason: 'after $end characters: "$now"',
      );
    }
  });

  test('a finished answer is left as it was written', () {
    expect(settledMarks(_answer), _answer);
  });

  test('straight quotes and dashes become proper ones', () {
    expect(
      typeset('"It\'s late," she said -- \'now\'...'),
      '“It’s late,” she said – ‘now’…',
    );
    expect(typeset('the \'90s, pages 12-14'), 'the ’90s, pages\u00a012–14');
    expect(typeset('on 2026-12-24'), 'on 2026-12-24');
  });

  test('maths reads as plain words', () {
    expect(plainMaths(r'r = \frac{h}{t^2} \times 60'), 'r = h / t² × 60');
    expect(plainMaths(r'\frac{a + b}{2}'), '(a + b) / 2');
    expect(readableMaths(r'when \(t\) grows'), 'when t grows');
    expect(readableMaths(r'costs $5 or $6'), r'costs $5 or $6');
  });

  group('sources', () {
    AnswerSource at(int n, int chapter, [int start = 0]) => AnswerSource(
      kind: SourceKind.book,
      label: 'Chapter $chapter',
      n: n,
      chapter: chapter,
      start: start,
    );

    test('follow the book and leave out what the answer never used', () {
      final sources = [at(1, 4), at(2, 1, 90), at(3, 1, 10), at(4, 2)];
      expect(usedSources('First [1]. Then [2, 3].', sources).map((s) => s.n), [
        3,
        2,
        1,
      ]);
    });

    test('are all kept when an older answer has no marks', () {
      expect(usedSources('No marks here.', [at(1, 2), at(2, 1)]), hasLength(2));
    });

    test('next to each other become one span', () {
      expect(chapterSpans([at(1, 27), at(2, 26), at(3, 28), at(4, 3)]), [
        (from: 3, to: 3),
        (from: 26, to: 28),
      ]);
    });

    test('a number nobody sent leads nowhere', () {
      expect(citedBy('[9]', [at(1, 2)]), isEmpty);
    });
  });

  group('another chat', () {
    AnswerSource other(String label, {String? thread = 't1'}) =>
        AnswerSource(kind: SourceKind.chat, label: label, thread: thread, n: 1);

    test('goes by its title, unless it has none to show', () {
      expect(other('Who keeps the lamp?').chatTitle, 'Who keeps the lamp?');
      for (final label in [
        'Another chat about this book',
        'A chat from later in this book',
        'New conversation',
        '',
      ]) {
        expect(other(label).chatTitle, isNull, reason: label);
      }
      expect(other('A chat you deleted', thread: null).chatTitle, isNull);
    });

    test('has a title that is cut at a word', () {
      expect(shortName('The lamp'), 'The lamp');
      expect(
        shortName('Why did Mara, of all people, stay?'),
        'Why did Mara, of all…',
      );
      expect(
        shortName('Thunderstormsoverthequayside'),
        'Thunderstormsovertheq…',
      );
    });

    test('that was cut keeps the whole sentence when it opens', () {
      const cut = AnswerSource(
        kind: SourceKind.book,
        label: 'Chapter 2',
        quote: 'The lamp went out…',
        after: 'and Mara waited.',
        start: 10,
        end: 27,
      );
      expect((cut.cut, cut.onPage), (true, 'The lamp went out'));
    });
  });

  test('old dots become a list', () {
    expect(listed('Seen\n• One\n• Two • three'), 'Seen\n- One\n- Two • three');
  });

  test('sources without numbers are all kept', () {
    const old = AnswerSource(kind: SourceKind.book, label: 'Chapter 2');
    expect(usedSources('So it seems. [1]', [old]), [old]);
  });
}
