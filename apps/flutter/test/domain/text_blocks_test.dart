import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/hyphen_rules.dart';
import 'package:wordperch_playground/domain/text_blocks.dart';

const _prose =
    'The old iron key was still cold, and Mara held it close as she walked down to the water.';

List<BlockKind> _kinds(
  List<String> parts, [
  List<MarkedRange> marks = const [],
]) => [for (final b in TextBlocks(parts.join('\n\n'), marks).all) b.kind];

String _split(String word, [HyphenLanguage at = HyphenLanguage.english]) {
  final points = HyphenRules(at).points(word);
  return [
    for (final (i, letter) in word.split('').indexed)
      points.contains(i) ? '-$letter' : letter,
  ].join();
}

void main() {
  test('a scene break is an ornament and opens a new section', () {
    for (final sign in ['* * *', '***', '⁂', '—', '• • •', '#']) {
      final blocks = TextBlocks('$_prose\n\n$sign\n\n$_prose\n\n$_prose', []);
      expect(blocks.all[1].kind, BlockKind.ornament, reason: sign);
      expect(blocks.opensSection(2), isTrue);
      expect(blocks.opensSection(3), isFalse);
    }
  });

  test('marked headings and epigraphs keep their kind', () {
    final source = 'The Crossing\n\nA river has two banks.\n\n$_prose';
    final blocks = TextBlocks(source, [
      (start: 0, end: 12, kind: 'heading', level: 1),
      (start: 14, end: 36, kind: 'epigraph', level: 0),
    ]);
    expect(blocks.all.map((b) => b.kind), [
      BlockKind.heading,
      BlockKind.epigraph,
      BlockKind.prose,
    ]);
    expect(blocks.opensSection(2), isTrue);
  });

  test('verse, lists and signatures are set lines, but dialogue is prose', () {
    expect(
      _kinds([
        _prose,
        'The river has no memory,',
        'the ferry has no bell;',
        'the lamp upon the far bank',
        'is all there is to tell.',
        _prose,
      ]),
      [BlockKind.prose, ...List.filled(4, BlockKind.line), BlockKind.prose],
    );
    expect(_kinds([_prose, 'Two lamps', 'One brass key', 'Rope']), [
      BlockKind.prose,
      ...List.filled(3, BlockKind.line),
    ]);
    expect(_kinds([_prose, 'With love,', 'Mara', _prose]), [
      BlockKind.prose,
      BlockKind.line,
      BlockKind.line,
      BlockKind.prose,
    ]);
    expect(_kinds([_prose, '“Who is it?”', '“Jory.”', '“Come in.”', _prose]), [
      ...List.filled(5, BlockKind.prose),
    ]);
  });

  test('a run that could be prose stays prose', () {
    for (final parts in [
      ['He ran', 'She followed.'],
      ['Nobody came.', 'The lamp went out.', 'Mara waited.'],
      ['And then', _prose],
      ['“Wait”', '“For what”', '“For me”', '“No”'],
      ['The lamp was low.', 'The river was wide.', 'She slept.'],
      ['— Who is it', '— Jory', '— Come in'],
      ['Silence', 'Then a bell.', 'Then nothing.'],
    ]) {
      expect(_kinds([_prose, ...parts, _prose]).toSet(), {
        BlockKind.prose,
      }, reason: parts.join(' / '));
    }
    expect(_kinds([_prose, 'Lamp', 'Rope', 'Key', 'She nodded.', _prose]), [
      BlockKind.prose,
      ...List.filled(3, BlockKind.line),
      BlockKind.prose,
      BlockKind.prose,
    ]);
  });

  test('a chapter without a marked heading still opens cleanly', () {
    final blocks = TextBlocks('Chapter One\n\n$_prose\n\n$_prose', []);
    expect(blocks.all.first.kind, BlockKind.line);
    expect(blocks.opensSection(1), isTrue);
    expect(blocks.opensSection(2), isFalse);
    expect(TextBlocks(_prose, []).opensSection(0), isTrue);
  });

  test('an offset in the gap belongs to the paragraph after it', () {
    final blocks = TextBlocks('One two.\n\nThree four.', []);
    expect(blocks.pastGap(3), 3);
    expect(blocks.pastGap(8), 10);
    expect(blocks.pastGap(9), 10);
    expect(blocks.pastGap(10), 10);
  });

  test('English words break where a reader expects', () {
    expect(_split('biggest'), 'big-gest');
    expect(_split('themselves'), 'them-selves');
    expect(_split('complete'), 'com-plete');
    expect(_split('children'), 'chil-dren');
    expect(_split('pressures'), 'pres-sures');
    expect(_split('something'), 'some-thing');
    expect(_split('running'), 'run-ning');
    for (final word in [
      'singer',
      'farmer',
      'landing',
      'calling',
      'mother',
      'watching',
      'passed',
      'NASA',
      'Pre-war',
      'river',
      'strength',
      "didn't",
    ]) {
      expect(_split(word), word, reason: word);
    }
  });

  test('Spanish words break by syllable', () {
    String es(String word) => _split(word, HyphenLanguage.spanish);
    expect(es('ventana'), 'ven-tana');
    expect(es('escribir'), 'es-cri-bir');
    expect(es('caballo'), 'ca-ba-llo');
    expect(es('pregunta'), 'pre-gunta');
  });

  test('the language comes from the words themselves', () {
    expect(HyphenLanguage.of('$_prose $_prose'), HyphenLanguage.english);
    expect(
      HyphenLanguage.of(
        'La puerta de la casa era vieja y el río corría por el valle con la lluvia de marzo.',
      ),
      HyphenLanguage.spanish,
    );
    expect(
      HyphenLanguage.of(
        'Der alte Schlüssel lag noch kalt im Gras und niemand sprach auf dem Weg nach Hause zurück.',
      ),
      isNull,
    );
  });
}
