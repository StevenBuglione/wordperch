import 'chats.dart';

const _who =
    '| Who | What they want | Where you left them |\n'
    '| --- | --- | --- |\n'
    '| **Mara Vell** | To finish her mother’s map before the harbour closes | At the bridge, with the second key [1] |\n'
    '| **Jory** | To keep the gate shut, though he won’t say why | Walking back to the ferry [2] |\n'
    '| The keeper | To be believed about the night of the storm | In the lamp room |';

const _houses =
    '| House | People | Known for |\n'
    '| --- | --- | --- |\n'
    '| **North bank** | Mara and her mother | Maps, and the only boat that still crosses in winter |\n'
    '| | Tomas | Repairs the ferry and remembers every flood |\n'
    '| **South bank** | Jory | Holds the gate and its first key |';

const _places =
    '| Place | What happens there |\n'
    '| --- | --- |\n'
    '| The missing bridge | Mara finds the drawer empty and decides to cross alone |\n'
    '| The lamp room | The keeper’s story and the harbour log stop agreeing |';

const _hours =
    '| Tide | Time |\n| --- | --- |\n| High | 9:10 |\n| Low | 15:25 |';

SampleChat _about(
  String id,
  String title,
  int minutes,
  List<SampleTurn> turns,
) => (
  id: id,
  title: title,
  books: const ['test'],
  minutes: minutes,
  turns: turns,
  pinned: false,
  unread: false,
  apart: 1,
  from: null,
);

final tableChats = <SampleChat>[
  _about('tables', 'Who’s who so far?', 4, [
    (
      ask: 'Who’s who so far? Just the people I’ve met.',
      answer:
          'Three people matter so far, and **only one of them** has told you everything.\n\n$_who\n\n'
          '### What to watch\n\nJory **knows more** about the gate than he admits.',
    ),
  ]),
  _about('groups', 'Which families live by the river?', 50, [
    (
      ask: 'Which families live by the river?',
      answer: '$_houses\n\nThe two banks don’t trust each other yet.',
    ),
  ]),
  _about('places', 'Where has the story been?', 95, [
    (
      ask: 'Where has the story been?',
      answer: '$_places\n\nThe tides that night were:\n\n$_hours',
    ),
  ]),
  _about('river-people', 'Who’s who so far? (2)', 1500, [
    (
      ask: 'Who’s who so far?',
      answer:
          'Mara, Jory and the keeper. Nobody new has arrived since the storm.',
    ),
  ]),
  _about('river-quiz', 'Quiz me on what I’ve read', 3100, [
    (
      ask: 'Quiz me on what I’ve read.',
      answer: 'What did Mara find in the drawer?',
    ),
  ]),
];

const tablePreviews = {
  'river-quiz': 'Ask · No answer yet',
  'groups': 'Ask · The two banks don’t trust each other yet.',
  'places': 'Ask · The tides that night were:',
};

const tableSources = [
  ('The River Gate, chapter 1', 'Mara held the second key up to the lamp.'),
  ('The River Gate, chapter 2', 'Jory was already walking back to the ferry.'),
  ('The River Gate, chapter 3', null),
  ('The River Gate, chapter 4', 'The log said dark until midnight.'),
  ('The River Gate, chapter 6', 'Nobody had asked the keeper.'),
];
