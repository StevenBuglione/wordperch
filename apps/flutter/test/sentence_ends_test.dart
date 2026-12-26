import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/narration.dart';

List<String> cut(String text) => [
  for (final at in utterances(text)) text.substring(at.start, at.end),
];

void main() {
  test('a title or an initial does not end a sentence', () {
    expect(cut('“Sign here,” said Mrs. Orr. Then Dr. J. R. Hale left.'), [
      '“Sign here,” said Mrs. Orr.',
      'Then Dr. J. R. Hale left.',
    ]);
  });

  test('a line and who says it stay together', () {
    expect(cut('“Wait!” said Mara. “Why?” Jory asked. … and then'), [
      '“Wait!” said Mara.',
      '“Why?”',
      'Jory asked.',
      '… and then',
    ]);
  });

  test('a new paragraph always begins a new sentence', () {
    expect(cut('He met Mr.\nand left. So did I. We went.'), [
      'He met Mr.',
      'and left.',
      'So did I.',
      'We went.',
    ]);
  });

  test('ranges stay in order, within the limit, and lose no word', () {
    final long = List.filled(150, 'Mr. Hale said no, and').join(' ');
    final text =
        '$long.\n\n  “Wait!” said Mara.  Mrs. Orr left…\nThen J. R. '
        'came. $long';
    final found = utterances(text);
    var from = 0;
    for (final at in found) {
      expect(text.substring(from, at.start).trim(), isEmpty);
      expect(at.end, greaterThan(at.start));
      expect(at.end - at.start, lessThanOrEqualTo(600));
      from = at.end;
    }
    expect(text.substring(from).trim(), isEmpty);
  });

  test('Spanish titles, spoken lines and quotation marks', () {
    expect(cut('—¡Espera! —dijo Mara. La Sra. Orr no vio al Dr. Hale.'), [
      '—¡Espera! —dijo Mara.',
      'La Sra. Orr no vio al Dr. Hale.',
    ]);
    expect(cut('«No lo sé.» Mara salió. D. Tomás y Ud. se van.'), [
      '«No lo sé.»',
      'Mara salió.',
      'D. Tomás y Ud. se van.',
    ]);
  });

  test('a sentence that really ends in a title or initial runs on', () {
    expect(cut('They only called him Mr. Nobody asked. It was K. We left.'), [
      'They only called him Mr. Nobody asked.',
      'It was K. We left.',
    ]);
    expect(cut('Solo decían Sr.\nNadie preguntó.'), [
      'Solo decían Sr.',
      'Nadie preguntó.',
    ]);
  });

  test('a place saved under the old rule opens at the same words', () {
    const text =
        '“Sign here,” said Mrs. Orr. “Wait!” said Mara. —¡Ya! —dijo J. R. '
        'Hale.\nThen Mr. Hale left. So did I.';
    final old = RegExp(r'[.!?…]["”’)\]]?\s+|\n+');
    final track = NarrationTrack(text);
    for (final place in [
      0,
      for (final end in old.allMatches(text)) end.end,
      for (final word in track.words) word.start,
    ]) {
      final now = track.rest(place)!;
      expect(now.start, place);
      expect(track.sentences[track.sentence(place)].end, now.end);
    }
  });
}
