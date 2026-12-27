import 'dart:async';

import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/test_rounds.dart';
import 'package:wordperch_playground/domain/catch_up.dart';
import 'package:wordperch_playground/domain/test_me.dart';

Json passage(int chapter, String quote) => {
  'chapter': chapter,
  'href': 'chapter-$chapter',
  'start': 40,
  'end': 40 + quote.length,
  'quote': quote,
};

Json lit(String quote, String line) {
  final start = quote.indexOf(line);
  return {'start': start, 'end': start + line.length};
}

const _charlotte =
    '“I see what you are feeling,” replied Charlotte; “you must be surprised, very much surprised, so lately as Mr. Collins was wishing to marry you. But when you have had time to think it all over, I hope you will be satisfied with what I have done. I am not romantic, you know. I never was.”';
const _bennet =
    '“An unhappy alternative is before you, Elizabeth. From this day you must be a stranger to one of your parents. Your mother will never see you again if you do not marry Mr. Collins, and I will never see you again if you do.”';
const _accepted =
    'The strangeness of Mr. Collins’s making two offers of marriage within three days was nothing in comparison of his being now accepted.';
const _home =
    '“I am not romantic, you know. I never was. I ask only a comfortable home; and, considering Mr. Collins’s character, connections, and situation in life, I am convinced that my chance of happiness with him is as fair as most people can boast on entering the marriage state.”';

final Json novelOrder = {
  'id': 'order',
  'kind': 'order',
  'choices': [
    {
      'id': 'proposal',
      'text': 'Mr. Collins proposes to Elizabeth',
      'chapter': 19,
    },
    {
      'id': 'wickham',
      'text': 'Wickham tells his side of the story',
      'chapter': 16,
    },
    {
      'id': 'charlotte',
      'text': 'Charlotte says yes to Mr. Collins',
      'chapter': 22,
    },
    {'id': 'ball', 'text': 'Elizabeth dances with Mr. Darcy', 'chapter': 18},
  ],
  'answer': ['wickham', 'ball', 'proposal', 'charlotte'],
  'from': passage(22, _accepted),
};
final Json novelVoice = {
  'id': 'voice',
  'kind': 'voice',
  'choices': [
    {'id': 'jane', 'text': 'Jane'},
    {'id': 'charlotte', 'text': 'Charlotte'},
    {'id': 'elizabeth', 'text': 'Elizabeth'},
  ],
  'answer': ['charlotte'],
  'from': passage(22, _charlotte),
  'lit': lit(_charlotte, 'I am not romantic, you know. I never was.'),
};
final Json novelPlace = {
  'id': 'place',
  'kind': 'place',
  'choices': <Json>[],
  'answer': <String>[],
  'from': passage(20, _bennet),
  'lit': lit(_bennet, 'I will never see you again if you do.'),
};
final Json novelWords = {
  'id': 'words',
  'kind': 'words',
  'choices': <Json>[],
  'answer': <String>[],
  'from': passage(22, _home),
  'prompt': 'Why does Charlotte accept Mr. Collins?',
  'chapter': 22,
  'judged': true,
};
final Json plainWords = {...novelWords, 'judged': false}..remove('prompt');

Json round(List<Json> questions, {int chapters = 23, List<String>? titles}) => {
  'round': 'sample',
  'chapters': [
    for (var number = 1; number <= chapters; number++)
      {
        'number': number,
        if (titles != null && number <= titles.length)
          'title': titles[number - 1],
      },
  ],
  'questions': questions,
};

final novelRound = round([novelVoice, novelPlace, novelOrder, novelWords]);

const _seeds =
    'Linnæus has calculated that if an annual plant produced only two seeds—and there is no plant so unproductive as this—and their seedlings next year produced two, and so on, then in twenty years there would be a million plants.';
const _progeny =
    'There is no exception to the rule that every organic being naturally increases at so high a rate, that if not destroyed, the earth would soon be covered by the progeny of a single pair.';
const _bees =
    'Hence it is quite credible that the presence of a feline animal in large numbers in a district might determine, through the intervention first of mice and then of bees, the frequency of certain flowers in that district!';

final scienceRound = round(
  [
    {
      'id': 'voice',
      'kind': 'voice',
      'choices': [
        {'id': 'malthus', 'text': 'Malthus'},
        {'id': 'candolle', 'text': 'Augustin Pyramus de Candolle'},
        {'id': 'linnaeus', 'text': 'Linnæus'},
      ],
      'answer': ['linnaeus'],
      'from': passage(3, _seeds),
      'lit': lit(_seeds, 'in twenty years there would be a million plants'),
    },
    {
      'id': 'place',
      'kind': 'place',
      'choices': <Json>[],
      'answer': <String>[],
      'from': passage(3, _progeny),
      'lit': lit(
        _progeny,
        'if not destroyed, the earth would soon be covered by the progeny of a single pair',
      ),
    },
    {
      'id': 'order',
      'kind': 'order',
      'choices': [
        {
          'id': 'pigeons',
          'text':
              'He keeps every breed of pigeon he can buy, and joins two of the London pigeon clubs',
          'chapter': 1,
        },
        {
          'id': 'clover',
          'text': 'Cats decide how much red clover grows near a village',
          'chapter': 3,
        },
        {
          'id': 'species',
          'text': 'Nobody can say where a variety ends and a species begins',
          'chapter': 2,
        },
      ],
      'answer': ['pigeons', 'species', 'clover'],
      'from': passage(3, _bees),
    },
  ],
  chapters: 4,
  titles: const [
    'Variation under Domestication',
    'Variation under Nature',
    'Struggle for Existence',
    'Natural Selection; or the Survival of the Fittest',
  ],
);

TestRound? roundFrom(Json found) => testRound(wire.TestRound.fromJson(found));

TestRound sampleRound([Json? found]) => roundFrom(found ?? novelRound)!;

class SampleRounds implements TestRounds {
  SampleRounds({this.found, this.judged = answered});
  final TestRound? found;
  final TestJudged judged;
  final said = <String>[];
  int asked = 0;
  bool reached = true;
  Completer<void> reading = Completer()..complete();

  static const _from = BookLine(_home, 22, href: 'chapter-22', end: 60);
  static const answered = TestJudged(
    JudgedState.ready,
    covered: [CatchUpItem('She wants a comfortable home', _from)],
    left: [
      CatchUpItem(
        'She thinks her chances are as good as most',
        BookLine(
          'I am convinced that my chance of happiness with him is as fair as most people can boast on entering the marriage state.',
          22,
          href: 'chapter-22',
          start: 180,
          end: 300,
        ),
      ),
    ],
  );

  @override
  Future<TestRound?> round(String book) async {
    asked++;
    if (!reached) throw const ApiFailure(0, 'unreachable');
    return found;
  }

  @override
  Stream<TestJudged> judge(
    String book, {
    required String round,
    required String question,
    required String said,
  }) async* {
    this.said.add(said);
    yield const TestJudged(JudgedState.making);
    await reading.future;
    yield judged;
  }
}
