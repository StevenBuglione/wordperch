const casePapers = [
  {
    'id': 'jonathan',
    'kind': 'letter',
    'head': 'Dear Mr. Hawkins,',
    'text': 'My work here is nearly done, and I start for home in a few days…',
    'date': 'Dated 12 June',
    'day': 612,
    'x': 12.0,
    'y': 14.0,
    'turn': -.022,
  },
  {
    'id': 'log',
    'kind': 'log',
    'head': 'Log of the Demeter',
    'text':
        'Another man missing. We’re all afraid now. Fifty boxes of earth in the hold. No one knows why.',
    'date': 'July',
    'day': 716,
    'x': 196.0,
    'y': 34.0,
    'turn': .025,
  },
  {
    'id': 'news',
    'kind': 'news',
    'head': 'The great storm at Whitby',
    'text':
        'A strange ship ran ashore with a dead man lashed to the wheel. A huge dog leapt from the bow.',
    'date': '8 August',
    'day': 808,
    'x': 26.0,
    'y': 190.0,
    'turn': .015,
  },
  {
    'id': 'mina',
    'kind': 'letter',
    'head': 'My journal',
    'text':
        'Lucy walked in her sleep again. She has two tiny red marks on her throat.',
    'date': '11 August',
    'day': 811,
    'x': 206.0,
    'y': 222.0,
    'turn': -.03,
  },
  {
    'id': 'wire',
    'kind': 'wire',
    'head': 'Telegram for Dr. Seward',
    'text': 'Do not fail to be with Lucy tonight. Van Helsing',
    'date': 'Late by a day',
    'day': 917,
    'x': 14.0,
    'y': 362.0,
    'turn': -.018,
  },
  {
    'id': 'wolf',
    'kind': 'news',
    'head': 'The escaped wolf',
    'text':
        'A grey wolf broke out of the zoo. It was back by morning, its head cut by broken glass.',
    'date': '18 September',
    'day': 918,
    'x': 208.0,
    'y': 326.0,
    'turn': .02,
  },
];

const caseLinks = [
  {
    'a': 'log',
    'b': 'news',
    'note':
        'The same ship. The boxes in the hold came ashore at Whitby, and so did whatever was with them.',
  },
  {
    'a': 'news',
    'b': 'mina',
    'note':
        'Three nights apart, on the same cliff. The dog ran toward the churchyard where Mina found Lucy.',
  },
  {
    'a': 'wolf',
    'b': 'wire',
    'note':
        'The telegram came a day late. On the night it was meant to protect, a wolf broke Lucy’s window.',
  },
  {
    'a': 'jonathan',
    'b': 'log',
    'note':
        'The Count made Jonathan write this and pick a false date. By the time the ship sailed, no one was looking for him.',
  },
];

const secretPeople = [
  {'id': 'you', 'name': 'You'},
  {'id': 'jonathan', 'name': 'Jonathan'},
  {'id': 'mina', 'name': 'Mina', 'since': 5},
  {'id': 'lucy', 'name': 'Lucy', 'since': 5, 'gone': 12},
  {'id': 'seward', 'name': 'Dr. Seward', 'since': 5},
  {'id': 'helsing', 'name': 'Van Helsing', 'since': 9},
  {'id': 'arthur', 'name': 'Arthur', 'since': 5},
];

const secrets = [
  {
    'short': 'Castle',
    'since': 2,
    'title': 'What happened in the castle',
    'detail':
        'Mina holds the answer in her hands. She promised not to read Jonathan’s journal.',
    'knows': [
      {'who': 'you', 'since': 2},
      {'who': 'jonathan', 'since': 2},
      {'who': 'mina', 'since': 9, 'level': .4},
    ],
  },
  {
    'short': 'Cliff',
    'since': 8,
    'title': 'What Mina saw on the cliff',
    'detail':
        'Mina tells nobody, to protect Lucy’s name. Lucy only half remembers.',
    'knows': [
      {'who': 'you', 'since': 8},
      {'who': 'mina', 'since': 8},
      {'who': 'lucy', 'since': 8, 'level': .4},
    ],
  },
  {
    'short': 'Bites',
    'since': 8,
    'title': 'What’s draining Lucy',
    'detail':
        'Van Helsing suspects something and won’t say it. Dr. Seward sees the marks and is baffled.',
    'knows': [
      {'who': 'you', 'since': 8},
      {'who': 'helsing', 'since': 10},
      {'who': 'seward', 'since': 10, 'level': .35},
    ],
  },
  {
    'short': 'London',
    'since': 13,
    'title': 'The Count is in London',
    'detail':
        'Jonathan sees him and then forgets. The one witness doesn’t trust his own eyes.',
    'knows': [
      {'who': 'you', 'since': 13},
      {'who': 'jonathan', 'since': 13, 'level': .5},
      {'who': 'mina', 'since': 13, 'level': .35},
    ],
  },
];

const lastArcs = [
  {
    'from': 5,
    'to': 26,
    'before': 'Mina is teaching herself shorthand and typing.',
    'mark': 'you underlined this',
    'after':
        'It’s her typed records, and her reasoning, that work out which way the Count is fleeing.',
  },
  {
    'from': 4,
    'to': 23,
    'before': 'Fifty boxes of earth in the castle chapel.',
    'mark': 'you wrote “why earth?”',
    'after':
        'He has to rest in them. The hunt is for the boxes, one by one, until a single box is left.',
  },
  {
    'from': 12,
    'to': 16,
    'before': 'After her death, Lucy looks more beautiful than ever.',
    'mark': 'you highlighted this at 1 a.m.',
    'after': 'She’s one of them now. Arthur has to set her free.',
  },
  {
    'from': 6,
    'to': 21,
    'before': 'Renfield is waiting for his “Master”.',
    'mark': 'you guessed he’d turn',
    'after':
        'He does. He tries to hold the Count back for Mina’s sake, and it kills him.',
  },
];
