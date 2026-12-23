typedef SampleTurn = ({String ask, String answer});
typedef SampleOrigin = ({String thread, String title});
typedef SampleChat = ({
  String id,
  String title,
  List<String> books,
  int minutes,
  List<SampleTurn> turns,
  bool pinned,
  bool unread,
  int apart,
  SampleOrigin? from,
});

const _hour = 60;
const _day = 24 * _hour;

const coverless = (id: 'letters', title: 'Letters from the Low Country');

SampleChat _chat(
  String id,
  String title,
  List<String> books,
  int minutes,
  List<SampleTurn> turns, {
  bool pinned = false,
  bool unread = false,
  int apart = 1,
  SampleOrigin? from,
}) => (
  id: id,
  title: title,
  books: books,
  minutes: minutes,
  turns: turns,
  pinned: pinned,
  unread: unread,
  apart: apart,
  from: from,
);

SampleChat bridgeChat(String answer) => _chat(
  'crossing',
  'The missing bridge',
  ['test'],
  175,
  [(ask: 'Why does the old map matter?', answer: answer)],
);

final sampleChats = <SampleChat>[
  _chat('journal', 'Keeping track of a mystery', [], 8 * _day, [
    (
      ask: 'How should I keep track of a mystery?',
      answer:
          'Write down three short lists as you go: what you know, what you suspect, and the one detail that would change your mind.\n\nThe third list is the useful one. It tells you what to look for in the next chapter.',
    ),
  ]),
  _chat(
    'ferry',
    'Who has the second key',
    ['test'],
    38,
    [
      (
        ask: 'Who has the second key?',
        answer:
            'Most likely Jory. He is the only person seen near the gate before Mara finds the drawer empty.\n\nThe story hasn’t confirmed it yet, so treat it as a good guess.',
      ),
    ],
    unread: true,
  ),
  _chat(
    'lamp',
    'Is the keeper telling the truth',
    ['v1'],
    5 * _hour,
    [
      (
        ask: 'Is the keeper telling the truth about the night of the storm?',
        answer:
            'Not all of it. She says the lamp was lit at nine, but the harbour log in chapter 1 has it dark until midnight.',
      ),
    ],
  ),
  _chat(
    'dye',
    'How the indigo was made',
    ['v4'],
    26 * _hour,
    [
      (
        ask: 'How was the indigo in the letters made?',
        answer:
            'From fermented leaves, beaten in water until the blue settled at the bottom. The letters describe the smell better than any chemistry book.',
      ),
    ],
  ),
  _chat(
    'two-orchards',
    'Two orchards, two endings',
    ['v2', 'v7'],
    30 * _hour,
    [
      (
        ask: 'Compare the endings of Orchard and Night Orchard.',
        answer:
            'Both families give up the land. In Orchard it is a relief. In Night Orchard nobody says out loud that it was a mistake.',
      ),
    ],
  ),
  _chat(
    'moon',
    'Why there are two tides a day',
    ['v3'],
    3 * _day,
    [
      (
        ask: 'Why are there two high tides a day and not one?',
        answer:
            'The Moon pulls the near side of the ocean towards it and leaves the far side behind. The Earth turns through both bulges every day.',
      ),
    ],
    pinned: true,
  ),
  _chat(
    'photographs',
    'The photographs on the tram',
    ['v5'],
    4 * _day,
    [
      (
        ask: 'What do the photographs on the tram have in common?',
        answer:
            'Each one was taken from the same window seat. That is why the skyline leans to the left in all of them.',
      ),
    ],
  ),
  _chat('slow', 'Reading more when I’m tired', [], 5 * _day, [
    (
      ask: 'How can I read more when I’m tired in the evening?',
      answer:
          'Stop at an interesting line instead of the end of a chapter. Ten pages you want to return to beat thirty you have to push through.',
    ),
  ]),
  _chat(
    'clock',
    'What midnight means to the watchmaker',
    ['v6'],
    9 * _day,
    [
      (
        ask: 'Why does the clock always stop at midnight?',
        answer:
            'Midnight is when his brother left. He repairs every other clock in the street and leaves that one alone.',
      ),
    ],
  ),
  _chat(
    'ridge',
    'The first climb, step by step',
    ['v8'],
    12 * _day,
    [
      (
        ask: 'Walk me through the first climb.',
        answer:
            'They leave the hut at two, reach the ridge before the sun does, and turn back within sight of the top.',
      ),
    ],
  ),
  _chat(
    'melody',
    'The third note',
    ['v9'],
    16 * _day,
    [
      (
        ask: 'Why does the third note upset her?',
        answer:
            'It is the wrong note, and only her sister ever played it that way.',
      ),
    ],
  ),
  _chat(
    'yellow-chair',
    'The room missing from the plans',
    ['v10'],
    19 * _day,
    [
      (
        ask: 'Which plans leave out the blue room?',
        answer:
            'All three, but the oldest has a wall that is far too thick. That is where the room is.',
      ),
    ],
  ),
  _chat(
    'recipes',
    'A week of recipes from the village',
    ['v11'],
    23 * _day,
    [
      (
        ask: 'List the recipes in the order they appear.',
        answer:
            'Bread soup, lemon leaves with cheese, the Sunday rabbit, and an almond cake nobody writes down.',
      ),
    ],
  ),
  _chat(
    'signal',
    'Where the distress signal came from',
    ['v12'],
    27 * _day,
    [
      (
        ask: 'Where did the distress signal come from?',
        answer:
            'From inside the valley, on a radio that was signed out in the team’s own name.',
      ),
    ],
  ),
  _chat(
    'long-title',
    'Everything the mapmaker’s daughter knew about the islands beyond the last harbour',
    ['test'],
    33 * _day,
    [
      (
        ask: 'What did Mara know about the islands?',
        answer:
            'More than she admits. Her mother’s map has two islands that the printed one leaves out.',
      ),
    ],
  ),
  _chat(
    'father',
    'Her father’s last entry',
    ['v1'],
    38 * _day,
    [
      (
        ask: 'What does her father’s last entry say?',
        answer:
            'Only the weather and the word “north”. Everything else on the page was torn away.',
      ),
    ],
  ),
  _chat(
    'letters',
    'Who the letters were really for',
    ['letters'],
    41 * _day,
    [
      (
        ask: 'Who were the letters really for?',
        answer:
            'For the sister who never answered. The name at the top changes, but the questions don’t.',
      ),
    ],
  ),
  _chat(
    'pomegranate',
    'The pomegranate on the wall',
    ['v2'],
    47 * _day,
    [
      (
        ask: 'What does the last pomegranate stand for?',
        answer:
            'The harvest they missed. It hangs just out of reach every time someone thinks of leaving.',
      ),
    ],
  ),
  _chat('next-read', 'What to read after a long winter', [], 52 * _day, [
    (
      ask: 'What should I read after a long, slow winter book?',
      answer:
          'Something short with a strong voice. After Rain is on your shelf and takes about four hours.',
    ),
  ]),
  _chat(
    'glasshouse',
    'Letters in the glasshouse wall',
    ['v4'],
    58 * _day,
    [
      (
        ask: 'Who hid the letters in the wall?',
        answer:
            'The botanist’s aunt, the winter before the glass was replaced. The putty was still soft.',
      ),
    ],
  ),
  _chat(
    'estuary',
    'Rivers that run backwards',
    ['v3'],
    66 * _day,
    apart: _day + 95,
    from: (thread: 'moon', title: 'Why there are two tides a day'),
    [
      (
        ask: 'What is a tidal bore?',
        answer:
            'A wave that travels up a river when the tide comes in. It needs a wide mouth that narrows quickly, a gentle slope and a large difference between high and low water.\n\nThe book’s example is the Severn, where the front of the tide is squeezed until it stands up and moves inland as one long step.',
      ),
      (
        ask: 'How long does it last?',
        answer:
            'The front passes in seconds. Behind it the water keeps rising for about an hour, and it runs inland the whole time.\n\nThen the river wins again, and everything that was carried up comes back down.',
      ),
      (
        ask: 'Can a river really run backwards?',
        answer:
            'Yes, for a few minutes. A tidal bore pushes a single wave upstream against the current.',
      ),
    ],
  ),
  _chat(
    'three-mysteries',
    'Three mysteries by the water',
    ['test', 'v1', 'v10'],
    71 * _day,
    [
      (
        ask: 'What do my three mysteries share?',
        answer:
            'Water, a missing person and a drawing that is wrong on purpose.',
      ),
    ],
  ),
  _chat(
    'gears',
    'How the sun gear works',
    ['v6'],
    83 * _day,
    [
      (
        ask: 'How does the sun gear work?',
        answer:
            'It turns once a year. The small wheel beside it keeps the date honest in February.',
      ),
    ],
  ),
  _chat(
    'groves',
    'What the sisters inherit',
    ['v7'],
    97 * _day,
    [
      (
        ask: 'What do the sisters inherit?',
        answer:
            'The trees, the debt, and a letter that says which one to keep.',
      ),
    ],
  ),
  _chat(
    'weather',
    'Reading the weather on a ridge',
    ['v8'],
    118 * _day,
    [
      (
        ask: 'How do they read the weather on the ridge?',
        answer:
            'By the snow leaving the top. If it lifts straight up, they have an hour.',
      ),
    ],
  ),
  _chat('names', 'Remembering who is who', [], 131 * _day, [
    (
      ask: 'How do I remember who is who in a long family story?',
      answer:
          'Give each person one object. You will forget a cousin’s name long before you forget her red umbrella.',
    ),
  ]),
];
