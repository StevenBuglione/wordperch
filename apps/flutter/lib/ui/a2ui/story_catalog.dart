import 'package:a2ui_core/a2ui_core.dart';
import 'package:a2ui_flutter/a2ui_flutter.dart';
import 'package:flutter/widgets.dart';

import '../../domain/story_book.dart';
import '../../domain/story_question.dart';
import '../story/living_card.dart';
import '../story/people_page.dart';
import '../story/question_page.dart';
import '../story/recap_page.dart';
import '../story/round_end.dart';
import 'story_card.dart';

const bookStoryCatalogId = 'https://wordperch.app/a2ui/book-story/1';

const bookStoryProps = <String, List<String>>{
  'LivingCard': ['book', 'moments', 'people', 'words', 'ask'],
  'Recap': ['book', 'moments', 'people', 'title', 'short', 'writing', 'start'],
  'People': ['book', 'people', 'bonds', 'focus'],
  'Question': [
    'book',
    'people',
    'questions',
    'number',
    'given',
    'settled',
    'missed',
  ],
  'RoundEnd': ['book', 'people', 'questions', 'missed'],
};

const _acts = [
  'onOpen',
  'onClose',
  'onRead',
  'onPeople',
  'onQuiz',
  'onPassage',
  'onNext',
  'onRemind',
];

List<Map<String, Object?>> bookStoryRoot(String kind) => [
  {
    'id': 'root',
    'component': kind,
    for (final key in bookStoryProps[kind]!) key: {'@path': '/$key'},
    'touched': {'@path': '/touched'},
    for (final act in _acts)
      act: {
        'event': {
          'name': act,
          'context': {
            'touched': {'@path': '/touched'},
          },
        },
      },
  },
];

ComponentImplementation _card(
  String kind,
  Widget Function(ComponentProps p, StoryBook book) build,
) => storyCard(
  kind,
  (p, _) => build(p, StoryBook.of(p.value('book'))),
  values: [...bookStoryProps[kind]!, 'touched'],
  actions: _acts,
);

StoryDoors _doors(ComponentProps p) {
  void send(String act, [Object? touched]) {
    p.write('touched', touched);
    p.send(act);
  }

  return (
    close: () => send('onClose'),
    read: () => send('onRead'),
    people: () => send('onPeople'),
    quiz: () => send('onQuiz'),
    person: (id) => send('onPeople', id),
    passage: (chapter, at) => send('onPassage', {'chapter': chapter, 'at': at}),
  );
}

List<StoryQuestion> _questions(ComponentProps p, StoryBook book) {
  final people = storyPeople(p.value('people'), book);
  return [
    for (final row in storyRows(p.value('questions')))
      ?_sound(row, book, people),
  ];
}

StoryQuestion? _sound(StoryRow row, StoryBook book, List<StoryPerson> people) {
  final question = StoryQuestion.of(row);
  if (question == null) return null;
  return questionFault(question, book, people: people) == null
      ? question
      : null;
}

final bookStoryCatalog = CatalogImplementation(
  id: bookStoryCatalogId,
  protocolVersion: A2uiProtocolVersion.v1_0,
  components: [
    _card(
      'LivingCard',
      (p, book) => LivingCard(
        book: book,
        moments: storyMoments(p.value('moments'), book),
        people: storyPeople(p.value('people'), book),
        words: p.string('words') ?? '',
        ask: _sound(
          storyRow(p.value('ask')),
          book,
          storyPeople(p.value('people'), book),
        ),
        open: (at) {
          p.write('touched', at);
          p.send('onOpen');
        },
      ),
    ),
    _card(
      'Recap',
      (p, book) => RecapPage(
        book: book,
        moments: storyMoments(p.value('moments'), book),
        people: storyPeople(p.value('people'), book),
        title: p.string('title') ?? '',
        short: p.string('short') ?? '',
        writing: p.boolean('writing') ?? false,
        start: p.number('start')?.round(),
        doors: _doors(p),
      ),
    ),
    _card(
      'People',
      (p, book) => PeoplePage(
        book: book,
        people: storyPeople(p.value('people'), book),
        bonds: storyBonds(p.value('bonds'), book),
        focus: p.string('focus') ?? '',
        choose: (id) => p.write('focus', id),
        doors: _doors(p),
      ),
    ),
    _card('Question', _question),
    _card(
      'RoundEnd',
      (p, book) => RoundEnd(
        book: book,
        questions: _questions(p, book),
        missed: p.words('missed').toSet(),
        remind: () => p.send('onRemind'),
        doors: _doors(p),
      ),
    ),
  ],
);

Widget _question(ComponentProps p, StoryBook book) {
  final questions = _questions(p, book);
  if (questions.isEmpty) return const SizedBox.shrink();
  final number = p.whole('number', 1).clamp(1, questions.length);
  final question = questions[number - 1];
  return QuestionPage(
    book: book,
    people: storyPeople(p.value('people'), book),
    question: question,
    number: number,
    total: questions.length,
    given: p.words('given'),
    settled: p.boolean('settled') ?? false,
    answered: (given, {required right}) {
      if (!right) p.write('missed', [...p.words('missed'), question.id]);
    },
    next: () => p.send('onNext'),
    doors: _doors(p),
  );
}
