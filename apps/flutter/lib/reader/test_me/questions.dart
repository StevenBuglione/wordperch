enum TestKind { voice, place, order, words }

typedef TestChoice = ({String id, String text, int chapter});

class TestQuestion {
  const TestQuestion({
    required this.kind,
    required this.ask,
    required this.passage,
    required this.lit,
    required this.chapter,
    this.line = '',
    this.choices = const [],
    this.answer = '',
    this.points = const [],
    this.said = '',
  });
  final TestKind kind;
  final String ask, line, passage, answer, said;
  final List<String> lit;
  final int chapter;
  final List<TestChoice> choices;
  final List<({String text, String lit, bool covered})> points;
}

class TestRound {
  const TestRound({
    required this.title,
    required this.author,
    required this.sizes,
    required this.place,
    required this.questions,
    required this.again,
    required this.resume,
    required this.order,
    this.asset,
    this.names = const [],
  });
  final String title, author;
  final String? asset;
  final List<double> sizes;
  final List<String> names;
  final double place;
  final List<TestQuestion> questions;
  final List<({String text, int chapter})> again;
  final (String, String) resume;
  final List<String> order;

  TestQuestion of(TestKind kind) => questions.firstWhere((q) => q.kind == kind);
  String name(int chapter) => chapter <= names.length ? names[chapter - 1] : '';
}

const _novelSizes = <double>[
  8,
  8,
  17,
  11,
  9,
  23,
  20,
  20,
  17,
  22,
  16,
  8,
  16,
  12,
  17,
  35,
  13,
  51,
  18,
  17,
  20,
  17,
  16,
  14,
  20,
  22,
  15,
  12,
  20,
  10,
  18,
  18,
  20,
  18,
  32,
  20,
  14,
  18,
  16,
  16,
  32,
  17,
  50,
  24,
  14,
  24,
  40,
  20,
  30,
  30,
  18,
  30,
  40,
  14,
  34,
  34,
  18,
  30,
  30,
  18,
  16,
];

const novelRound = TestRound(
  title: 'Pride and Prejudice',
  author: 'Jane Austen',
  asset: 'assets/welcome/pride-and-prejudice.jpg',
  sizes: _novelSizes,
  place: .333,
  questions: [
    TestQuestion(
      kind: TestKind.voice,
      ask: 'Who says this?',
      line: '“I am not romantic, you know. I never was.”',
      choices: [
        (id: 'jane', text: 'Jane', chapter: 0),
        (id: 'charlotte', text: 'Charlotte', chapter: 0),
        (id: 'elizabeth', text: 'Elizabeth', chapter: 0),
      ],
      answer: 'charlotte',
      passage:
          '“I see what you are feeling,” replied Charlotte; “you must be surprised, very much surprised, so lately as Mr. Collins was wishing to marry you. But when you have had time to think it all over, I hope you will be satisfied with what I have done. I am not romantic, you know. I never was.”',
      lit: ['I am not romantic, you know. I never was.'],
      chapter: 22,
    ),
    TestQuestion(
      kind: TestKind.place,
      ask: 'Where does Mr. Bennet say this?',
      line: '“I will never see you again if you do.”',
      passage:
          '“An unhappy alternative is before you, Elizabeth. From this day you must be a stranger to one of your parents. Your mother will never see you again if you do not marry Mr. Collins, and I will never see you again if you do.”',
      lit: ['I will never see you again if you do.'],
      chapter: 20,
    ),
    TestQuestion(
      kind: TestKind.order,
      ask: 'What comes first?',
      choices: [
        (
          id: 'proposal',
          text: 'Mr. Collins proposes to Elizabeth',
          chapter: 19,
        ),
        (
          id: 'wickham',
          text: 'Wickham tells his side of the story',
          chapter: 16,
        ),
        (
          id: 'charlotte',
          text: 'Charlotte says yes to Mr. Collins',
          chapter: 22,
        ),
        (id: 'ball', text: 'Elizabeth dances with Mr. Darcy', chapter: 18),
      ],
      passage:
          'The strangeness of Mr. Collins’s making two offers of marriage within three days was nothing in comparison of his being now accepted.',
      lit: ['two offers of marriage within three days'],
      chapter: 22,
    ),
    TestQuestion(
      kind: TestKind.words,
      ask: 'Why does Charlotte accept Mr. Collins?',
      said: 'She wants a home of her own. It isn’t about love for her.',
      points: [
        (
          text: 'She was never romantic',
          lit: 'I am not romantic, you know. I never was.',
          covered: true,
        ),
        (
          text: 'She wants a comfortable home',
          lit: 'I ask only a comfortable home;',
          covered: true,
        ),
        (
          text: 'She thinks her chances are as good as most',
          lit:
              'my chance of happiness with him is as fair as most people can boast',
          covered: false,
        ),
      ],
      passage:
          '“I am not romantic, you know. I never was. I ask only a comfortable home; and, considering Mr. Collins’s character, connections, and situation in life, I am convinced that my chance of happiness with him is as fair as most people can boast on entering the marriage state.”',
      lit: [],
      chapter: 22,
    ),
  ],
  again: [
    (text: 'What Mr. Bennet tells Elizabeth', chapter: 20),
    (text: 'Why Charlotte likes her chances', chapter: 22),
  ],
  order: ['wickham', 'ball', 'proposal', 'charlotte'],
  resume: (
    'Elizabeth was sitting with her mother and sisters, reflecting on what she had heard, and doubting whether she was authorized to mention it, when Sir William Lucas himself appeared, sent by his daughter to announce her engagement to the family.',
    'With many compliments to them, and much self-gratulation on the prospect of a connection between the houses, he unfolded the matter,—to an audience not merely wondering, but incredulous;',
  ),
);

const scienceRound = TestRound(
  title: 'On the Origin of Species',
  author: 'Charles Darwin',
  sizes: [120, 56, 66, 150, 130, 110, 100, 90, 90, 90, 100, 95, 120, 100],
  names: [
    'Variation under Domestication',
    'Variation under Nature',
    'Struggle for Existence',
    'Natural Selection',
  ],
  place: .24,
  questions: [
    TestQuestion(
      kind: TestKind.voice,
      ask: 'Who worked this out?',
      line: '“in twenty years there would be a million plants”',
      choices: [
        (id: 'malthus', text: 'Malthus', chapter: 0),
        (id: 'candolle', text: 'Augustin Pyramus de Candolle', chapter: 0),
        (id: 'linnaeus', text: 'Linnæus', chapter: 0),
      ],
      answer: 'linnaeus',
      passage:
          'Linnæus has calculated that if an annual plant produced only two seeds—and there is no plant so unproductive as this—and their seedlings next year produced two, and so on, then in twenty years there would be a million plants.',
      lit: ['in twenty years there would be a million plants'],
      chapter: 3,
    ),
    TestQuestion(
      kind: TestKind.place,
      ask: 'Which chapter makes this point?',
      line: '“the earth would soon be covered by the progeny of a single pair”',
      passage:
          'There is no exception to the rule that every organic being naturally increases at so high a rate, that if not destroyed, the earth would soon be covered by the progeny of a single pair.',
      lit: ['the earth would soon be covered by the progeny of a single pair'],
      chapter: 3,
    ),
    TestQuestion(
      kind: TestKind.order,
      ask: 'How do cats help red clover?',
      choices: [
        (id: 'bees', text: 'More bees survive', chapter: 3),
        (id: 'cats', text: 'Many cats live nearby', chapter: 3),
        (id: 'flowers', text: 'More clover grows', chapter: 3),
        (id: 'mice', text: 'There are fewer mice', chapter: 3),
      ],
      passage:
          'Hence it is quite credible that the presence of a feline animal in large numbers in a district might determine, through the intervention first of mice and then of bees, the frequency of certain flowers in that district!',
      lit: ['first of mice and then of bees'],
      chapter: 3,
    ),
    TestQuestion(
      kind: TestKind.words,
      ask: 'Why must there be a struggle for existence?',
      said: 'More are born than can live, so they fight each other for room.',
      points: [
        (
          text: 'More are born than can survive',
          lit: 'more individuals are produced than can possibly survive',
          covered: true,
        ),
        (
          text: 'They compete with each other',
          lit: 'either one individual with another of the same species',
          covered: true,
        ),
        (
          text: 'They also face their surroundings',
          lit: 'with the physical conditions of life.',
          covered: false,
        ),
      ],
      passage:
          'Hence, as more individuals are produced than can possibly survive, there must in every case be a struggle for existence, either one individual with another of the same species, or with the individuals of distinct species, or with the physical conditions of life.',
      lit: [],
      chapter: 3,
    ),
  ],
  again: [(text: 'What living things struggle with', chapter: 3)],
  order: ['cats', 'mice', 'bees', 'flowers'],
  resume: (
    'It may be said that natural selection is daily and hourly scrutinising, throughout the world, every variation, even the slightest;',
    'rejecting that which is bad, preserving and adding up all that is good;',
  ),
);
