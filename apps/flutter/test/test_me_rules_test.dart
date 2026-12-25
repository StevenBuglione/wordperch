import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/test_me.dart';
import 'package:wordperch_playground/reader/test_me/run.dart';

import 'support/test_rounds.dart';

void main() {
  test('Fewer than two whole questions is no round at all', () {
    TestRound? of(List<Map<String, dynamic>> asked, {int chapters = 23}) =>
        roundFrom(round(asked, chapters: chapters));
    expect(of([]), isNull);
    expect(of([novelVoice]), isNull);
    expect(of([novelVoice, novelPlace], chapters: 2), isNull);
    expect(of([novelVoice, novelPlace])!.questions, hasLength(2));
    final broken = {
      ...novelVoice,
      'lit': {'start': 0, 'end': 9999},
    };
    expect(of([broken, novelPlace]), isNull);
  });

  test('The line is the exact piece of its passage', () {
    final voice = sampleRound().questions.first;
    expect(voice.line, 'I am not romantic, you know. I never was.');
  });

  test('Placing all but one places the last, and going back undoes', () {
    final run = TestRun(
      SampleRounds(),
      'book',
      sampleRound(round([novelOrder, novelPlace])),
    );
    addTearDown(run.dispose);
    run
      ..take('ball')
      ..take('wickham');
    expect(run.turn.placed, ['ball', 'wickham']);
    run.take('ball');
    expect(run.turn.placed, isEmpty);
    run
      ..take('wickham')
      ..take('ball')
      ..take('proposal')
      ..placedAll();
    expect(run.turn.placed.last, 'charlotte');
    expect(run.turn.right, isTrue);
    expect(run.again, isEmpty);
  });

  test('A miss is worth another look, once', () {
    final run = TestRun(SampleRounds(), 'book', sampleRound());
    addTearDown(run.dispose);
    run
      ..answer(const TestAnswer.voice('jane'))
      ..answer(const TestAnswer.voice('charlotte'));
    expect(run.turn.right, isFalse);
    expect(run.again.single.from.chapter, 22);
    final turn = run.turn;
    run.next();
    expect(turn.given?.voice, 'jane');
    expect(run.turn.given, isNull);
  });

  test('Own words are sent only when they can be read', () async {
    final source = SampleRounds();
    Future<TestTurn> tell(Map<String, dynamic> words, String said) async {
      final run = TestRun(
        source,
        'book',
        sampleRound(round([novelVoice, words])),
      )..next();
      addTearDown(run.dispose);
      run.tell(said);
      await pumpEventQueue();
      return run.turn;
    }

    expect((await tell(plainWords, 'A home')).telling, TellingStep.compares);
    expect((await tell(novelWords, ' ')).telling, TellingStep.compares);
    expect(source.said, isEmpty);
    expect((await tell(novelWords, ' A home ')).telling, TellingStep.told);
    expect(source.said, ['A home']);
  });

  test('An answer nobody can judge shows the passage', () async {
    final run = TestRun(
      SampleRounds(judged: const TestJudged(JudgedState.none)),
      'book',
      sampleRound(round([novelVoice, novelWords])),
    )..next();
    addTearDown(run.dispose);
    run.tell('A home');
    await pumpEventQueue();
    expect(run.turn.telling, TellingStep.compares);
    expect(run.turn.settled, isTrue);
    expect(run.again, isEmpty);
  });

  test('Chapters are known by their number, whatever the list leaves out', () {
    TestRound? listing(List<int> numbers) => roundFrom({
      ...round([novelVoice, novelPlace]),
      'chapters': [
        for (final number in numbers) {'number': number},
      ],
    });
    final gaps = listing([7, 8, 12, 20, 22]);
    final place = gaps!.questions.last;
    expect(place.kind, TestKind.place);
    expect(const TestAnswer.place(20).rightFor(place), isTrue);
    expect(const TestAnswer.place(4).rightFor(place), isFalse);
    expect(listing([7, 8, 12, 22]), isNull);
  });

  test('A missed order looks again at its last step, numbered or not', () {
    final order = {
      ...novelOrder,
      'from': {...novelOrder['from'] as Map<String, dynamic>, 'chapter': 0},
      'choices': [
        for (final choice in novelOrder['choices'] as List)
          {...choice as Map<String, dynamic>}..remove('chapter'),
      ],
    };
    for (final asked in [novelOrder, order]) {
      final found = sampleRound(round([novelVoice, asked])).questions.last;
      expect(found.kind, TestKind.order);
      expect(
        worthAnotherLook(found)!.words,
        found.choice(found.answer.last).text,
      );
      expect(
        worthAnotherLook(found)!.words,
        'Charlotte says yes to Mr. Collins',
      );
    }
  });
}
