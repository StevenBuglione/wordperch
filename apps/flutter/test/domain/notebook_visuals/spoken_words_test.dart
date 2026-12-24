import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook_visuals/spoken_words.dart';

List<(String, String)> pairs(SpokenScore score) => [
  for (final each in score.flights)
    (score.said[each.said].text, score.note[each.word].text),
];

void main() {
  test('words travel whatever their capitals and punctuation', () {
    final score = SpokenScore.of(
      'nobody in this family lies they just stop talking',
      'Nobody in this family lies. They just stop talking.',
    );
    expect(score.flights, hasLength(9));
    expect(score.inked, isEmpty);
    expect(score.unused, isEmpty);
    expect(pairs(score).first, ('nobody', 'Nobody'));
  });

  test('words keep their order and are used once', () {
    final score = SpokenScore.of('the map the key the door', 'the key the map');
    final said = [for (final each in score.flights) each.said];
    final words = [for (final each in score.flights) each.word];
    expect(said, [...said]..sort());
    expect(words, [...words]..sort());
    expect(said.toSet(), hasLength(said.length));
  });

  test('new words are written and dropped words are let go', () {
    final score = SpokenScore.of('I think she locked it', 'Mirela locked it');
    expect(score.inked.map((each) => score.note[each.word].text), ['Mirela']);
    expect(score.unused, {0, 1, 2});
  });

  test('every word of the note arrives before the end', () {
    for (final (said, note) in [
      ('', 'A note nobody said'),
      ('said and dropped', ''),
      ('彼女は凧を放す', '彼女は凧を放した。'),
      ('ella soltó la cometa', 'Soltó la cometa a propósito.'),
      (List.filled(120, 'long').join(' '), List.filled(120, 'long').join(' ')),
      ('short', List.filled(90, 'extraordinary').join(' ')),
    ]) {
      final score = SpokenScore.of(said, note);
      final arriving = {
        for (final each in score.flights) each.word,
        for (final each in score.inked) each.word,
      };
      expect(arriving, hasLength(wordsIn(note).length));
      for (final each in score.flights) {
        expect(each.start + SpokenScore.fly, lessThanOrEqualTo(score.length));
      }
      for (final each in score.inked) {
        expect(each.start + each.lasting, lessThanOrEqualTo(score.length));
      }
      expect(score.length, lessThan(4.5));
    }
  });
}
