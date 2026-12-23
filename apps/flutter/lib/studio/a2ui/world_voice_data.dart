const _count = {
  'id': 'count',
  'wears': 'robe',
  'color': 'black',
  'skin': 'pale',
  'hair': 'beard',
  'hairColor': 'black',
  'facing': 'left',
};
const _lucy = {
  'id': 'lucy',
  'wears': 'dress',
  'color': 'white',
  'hair': 'long',
  'hairColor': 'gold',
  'pose': 'sit',
};
const _mina = {
  'id': 'mina',
  'wears': 'dress',
  'color': 'teal',
  'hair': 'bun',
  'hairColor': 'brown',
};

const eyesViews = [
  {
    'id': 'mina',
    'letter': 'M',
    'name': 'Mina',
    'kind': 'book',
    'source': 'her journal, Chapter 8',
    'title': 'From across the harbour',
    'text':
        'She sees a white figure on their favorite seat, and something dark bending over it. A cloud covers the moon. She runs.',
    'scene': {
      'place': 'shore',
      'hour': 'night',
      'people': [
        {..._mina, 'at': 24, 'pose': 'reach'},
        {..._lucy, 'at': 66, 'depth': 'far'},
        {..._count, 'at': 76, 'depth': 'far', 'pose': 'bow'},
      ],
      'things': [
        {'kind': 'grave', 'at': 52, 'depth': 'far'},
        {'kind': 'grave', 'at': 90, 'depth': 'far'},
      ],
    },
  },
  {
    'id': 'lucy',
    'letter': 'L',
    'name': 'Lucy',
    'kind': 'book',
    'source': 'what she later tells Mina',
    'title': 'Like a dream',
    'text':
        'She remembers red eyes, and a feeling both sweet and bitter all around her. Then sinking, and Mina shaking her awake.',
    'scene': {
      'place': 'shore',
      'hour': 'night',
      'weather': 'fog',
      'mood': 'eerie',
      'color': 'purple',
      'close': true,
      'people': [
        {..._count, 'at': 62, 'pose': 'bow', 'size': 1.25},
        {..._lucy, 'at': 38},
      ],
    },
  },
  {
    'id': 'count',
    'letter': 'C',
    'name': 'The Count',
    'dark': true,
    'kind': 'guess',
    'source': 'the book never says',
    'title': 'Someone is coming',
    'text':
        'A small light is climbing the steps. There isn’t much time. He looks up once, and then the seat is empty.',
    'scene': {
      'place': 'shore',
      'hour': 'dusk',
      'mood': 'tense',
      'color': 'red',
      'people': [
        {
          ..._mina,
          'at': 16,
          'depth': 'far',
          'pose': 'walk',
          'holds': 'lantern',
        },
        {..._lucy, 'at': 50},
        {..._count, 'at': 74, 'size': 1.15},
      ],
      'things': [
        {'kind': 'grave', 'at': 92},
      ],
    },
  },
];

const _flyer = {
  'kind': 'flyer',
  'tall': 70,
  'color': 'cream',
  'parts': [
    {
      'tone': 'n',
      'd':
          'R-60 -92 3 54 0 R-22 -92 3 54 0 R18 -92 3 54 0 R46 -92 3 54 0 M46 -40 L100 -56 L100 -52 L46 -35 Z M-70 -62 L-112 -64 L-112 -60 L-70 -57 Z R-56 -8 160 5 2 M-34 -36 L-30 -5 H-26 L-30 -36 Z M34 -36 L38 -5 H42 L38 -36 Z',
    },
    {
      'tone': 'k',
      'd':
          'M-40 -41 Q-40 -46 -30 -46 L6 -50 Q18 -52 20 -45 L20 -41 Z M19 -56 Q26 -62 33 -54 L36 -53 V-51 H20 Z',
    },
    {'tone': 'n', 'd': 'M12 -46 L30 -42 L31 -45 L16 -50 Z'},
    {'tone': 'c', 'd': 'O26 -50 5'},
    {
      'tone': 'a',
      'd':
          'R-74 -98 128 7 3 R-80 -40 140 7 3 R88 -70 28 5 2 R88 -55 28 5 2 R-118 -84 9 42 2',
    },
    {'tone': 'm', 'd': 'E-78 -68 2.6 27'},
  ],
};
const _wilbur = {
  'id': 'wilbur',
  'wears': 'suit',
  'color': 'black',
  'hair': 'cap',
};

const eyesViewsTwo = [
  {
    'id': 'orville',
    'letter': 'O',
    'name': 'Orville',
    'kind': 'book',
    'source': 'from his diary that day',
    'title': 'Twelve seconds',
    'text':
        'He lies face down on the lower wing. The machine lifts, dips, and lifts again. Then the sand comes up to meet it.',
    'scene': {
      'place': 'desert',
      'hour': 'day',
      'weather': 'wind',
      'color': 'cream',
      'things': [
        {..._flyer, 'at': 50, 'up': 46, 'size': 1.25},
      ],
    },
  },
  {
    'id': 'wilbur',
    'letter': 'W',
    'name': 'Wilbur',
    'kind': 'book',
    'source': 'both brothers’ accounts',
    'title': 'Running beside the wing',
    'text':
        'He holds the wingtip steady as the machine gathers speed. Then there’s nothing left to hold.',
    'scene': {
      'place': 'desert',
      'hour': 'day',
      'weather': 'wind',
      'color': 'cream',
      'people': [
        {..._wilbur, 'at': 24, 'pose': 'walk'},
      ],
      'things': [
        {..._flyer, 'at': 62, 'up': 12, 'size': 1.1},
      ],
    },
  },
  {
    'id': 'daniels',
    'letter': 'D',
    'name': 'Daniels',
    'kind': 'outside',
    'source': 'his later interviews',
    'title': 'Behind the camera',
    'text':
        'John Daniels works at the lifesaving station. The brothers ask him to squeeze a rubber bulb if anything happens.',
    'scene': {
      'place': 'desert',
      'hour': 'dawn',
      'weather': 'wind',
      'color': 'cream',
      'people': [
        {
          'id': 'daniels',
          'at': 22,
          'depth': 'near',
          'pose': 'reach',
          'wears': 'coat',
          'color': 'brown',
          'hair': 'beard',
        },
        {..._wilbur, 'at': 84, 'depth': 'far'},
      ],
      'things': [
        {..._flyer, 'at': 62, 'depth': 'far', 'up': 24, 'size': 1.5},
        {
          'kind': 'camera',
          'at': 48,
          'tall': 62,
          'color': 'brown',
          'parts': [
            {
              'tone': 'n',
              'd':
                  'M-4 -58 L-26 0 H-20 L0 -54 Z M4 -58 L26 0 H20 L0 -54 Z R-2 -58 4 58 0',
            },
            {'tone': 'k', 'd': 'R-20 -96 36 38 3'},
            {'tone': 'a', 'd': 'R14 -88 14 22 2'},
            {'tone': 's', 'd': 'O28 -77 6'},
          ],
        },
      ],
    },
  },
];

const minaPen = {
  'name': 'Mina, by lamplight',
  'limit': 'She only knows up to Chapter 13',
  'hint': 'Write to Mina',
  'items': ['What about Lucy?', 'Who is the Count?', 'What happens next?'],
  'scene': {
    'place': 'room',
    'hour': 'night',
    'weather': 'rain',
    'mood': 'warm',
    'people': [
      {..._mina, 'at': 40, 'pose': 'sit'},
    ],
    'things': [
      {'kind': 'chair', 'at': 37},
      {'id': 'desk', 'kind': 'desk', 'at': 68, 'size': .85},
      {'kind': 'lamp', 'on': 'desk', 'at': 80},
      {'kind': 'letter', 'on': 'desk', 'at': 58},
    ],
    'beats': [
      {'text': 'She’s waiting for your letter.'},
      {'text': 'She’s writing back.', 'focus': 'mina'},
    ],
  },
  'answers': [
    {
      'words': ['lucy'],
      'asked': 'How are you feeling about Lucy?',
      'answer':
          'I had a telegram tonight. Lucy is gone, and her mother too. I keep thinking of the two of us on that seat by the churchyard. I should have written sooner.',
      'source': 'Built from the end of Chapter 13',
    },
    {
      'words': ['count', 'dracula'],
      'asked': 'Who is the Count?',
      'answer':
          'A nobleman abroad who bought a house through Jonathan’s firm. That’s all I was ever told. Why do you ask it like that?',
      'source': 'She doesn’t know what you know',
    },
    {
      'words': ['next', 'end'],
      'asked': 'What happens next?',
      'answer':
          'I’ve no more idea than you have. I only know I’m practising my typing, in case my husband’s work ever needs me.',
      'source': 'She can’t see past your page',
    },
    {
      'words': <String>[],
      'asked': 'Do you trust Jonathan?',
      'answer':
          'With my whole heart. He came back to me ill and frightened, and gave me his journal sealed. I haven’t opened it. If he needs me to know, I’ll know.',
      'source': 'Built from her letters and journal in Chapter 9',
    },
  ],
};

const crusoePen = {
  'name': 'Crusoe, by the fire',
  'limit': 'He only knows up to your page',
  'hint': 'Write to Crusoe',
  'items': ['What did you save?', 'Why keep a journal?', 'Will you get home?'],
  'scene': {
    'place': 'cave',
    'hour': 'night',
    'mood': 'warm',
    'people': [
      {
        'id': 'crusoe',
        'at': 38,
        'pose': 'sit',
        'wears': 'simple',
        'color': 'brown',
        'hair': 'beard',
        'hairColor': 'brown',
      },
    ],
    'things': [
      {'kind': 'chest', 'at': 34, 'size': .9},
      {'kind': 'fire', 'at': 64, 'size': .9},
      {'kind': 'dog', 'at': 84, 'facing': 'left'},
      {'kind': 'barrel', 'at': 12},
    ],
    'beats': [
      {'text': 'He’s watching the fire.'},
      {'text': 'He’s writing back.', 'focus': 'crusoe'},
    ],
  },
  'answers': [
    {
      'words': ['save', 'ship'],
      'asked': 'What did you save from the ship?',
      'answer':
          'Bread, rum, guns, tools, and paper and ink. I found money too, and laughed at it out loud. Then I took it anyway.',
      'source': 'Built from the days after the wreck',
    },
    {
      'words': ['journal', 'write'],
      'asked': 'Why keep a journal?',
      'answer':
          'So the days don’t run together. I water the ink to make it last, and it’s nearly too pale to read.',
      'source': 'Built from his own account of the ink',
    },
    {
      'words': ['home', 'next'],
      'asked': 'Will you get home?',
      'answer':
          'I can’t tell you. I cut a notch in a post every day, so at least I know how long I’ve waited.',
      'source': 'He can’t see past your page',
    },
    {
      'words': <String>[],
      'asked': 'Are you lonely?',
      'answer':
          'Most days. I’ve a dog, two cats and a table I made myself. I once wrote the good and the bad in two columns, like a merchant, and the good did better than you’d think.',
      'source': 'Built from his list of good and evil',
    },
  ],
};
