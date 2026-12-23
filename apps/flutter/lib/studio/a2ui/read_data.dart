const landSizes = [
  .52,
  .5,
  .44,
  .58,
  .3,
  .56,
  .66,
  .72,
  .48,
  .64,
  .4,
  .8,
  .6,
  .5,
  .5,
  .5,
  .5,
  .5,
  .5,
  .5,
  .5,
  .5,
  .5,
  .5,
  .5,
  .5,
  .5,
];
const landNotes = [
  'The road to the castle',
  'The mirror and the locked doors',
  'The three women',
  'The fifty boxes of earth',
  'Lucy’s three proposals',
  'Whitby, and an old sailor’s stories',
  'The storm, and the Demeter',
  'Something on the cliff',
  'A wedding in a hospital',
  'Van Helsing arrives',
  'Garlic flowers and a broken window',
  'Four men give their blood',
  'A face in Piccadilly',
];

const landLights = [
  {
    'chapter': 1,
    'at': .55,
    'text':
        'I read that every known superstition in the world is gathered into the horseshoe of the Carpathians.',
  },
  {
    'chapter': 2,
    'at': .45,
    'text': 'But there was no reflection of him in the mirror!',
  },
  {
    'chapter': 5,
    'at': .4,
    'text':
        'I am longing to be with you, and by the sea, where we can talk together freely.',
  },
  {
    'chapter': 7,
    'at': .5,
    'text':
        'The ship comes in with a dead man lashed to the wheel. You marked this one twice.',
  },
  {
    'chapter': 8,
    'at': .35,
    'text': 'Something long and dark bends over Lucy on the churchyard seat.',
  },
  {
    'chapter': 12,
    'at': .4,
    'text':
        'Your note: “How many people can they lose before someone says the word?”',
  },
];

const landThreads = [
  {
    'name': 'Blood',
    'color': 0xffff4d4d,
    'hits': [
      {
        'chapter': 2,
        'at': .5,
        'text': 'Jonathan cuts himself shaving, and the Count’s eyes blaze.',
      },
      {
        'chapter': 6,
        'at': .6,
        'text':
            'Renfield starts a food chain in his cell: flies, spiders, birds.',
      },
      {
        'chapter': 8,
        'at': .4,
        'text':
            'Two tiny red points on Lucy’s throat. Mina blames a safety pin.',
      },
      {
        'chapter': 10,
        'at': .5,
        'text': 'Arthur gives Lucy the first transfusion.',
      },
      {
        'chapter': 12,
        'at': .45,
        'text': 'Quincey gives his. He is the fourth.',
      },
    ],
  },
  {
    'name': 'Doors and windows',
    'color': 0xff62c4ff,
    'hits': [
      {
        'chapter': 2,
        'at': .7,
        'text': 'Doors, doors, doors everywhere, and all locked and bolted.',
      },
      {
        'chapter': 3,
        'at': .4,
        'text':
            'Jonathan sees the Count climb down the wall outside his window.',
      },
      {
        'chapter': 8,
        'at': .8,
        'text': 'Twice in one night, Lucy tries to get out in her sleep.',
      },
      {
        'chapter': 11,
        'at': .5,
        'text': 'A wolf breaks the glass on the night she’s alone.',
      },
    ],
  },
  {
    'name': 'Things written down',
    'color': 0xffc7a2ff,
    'hits': [
      {
        'chapter': 2,
        'at': .3,
        'text':
            'Jonathan keeps his diary in shorthand, so the Count can’t read it.',
      },
      {
        'chapter': 4,
        'at': .5,
        'text':
            'The Count makes him write three letters with dates still to come.',
      },
      {
        'chapter': 7,
        'at': .5,
        'text':
            'The captain’s log is the only witness to what happened at sea.',
      },
      {
        'chapter': 9,
        'at': .5,
        'text': 'Jonathan gives Mina the diary, sealed, as a wedding promise.',
      },
      {
        'chapter': 13,
        'at': .5,
        'text': 'The papers report children who followed a “bloofer lady”.',
      },
    ],
  },
];

const mirrorPage = [
  {
    'text':
        'I only slept a few hours when I went to bed, and feeling that I could not sleep any more, got up.',
  },
  {
    'lift': true,
    'scene': {
      'place': 'room',
      'hour': 'dawn',
      'mood': 'eerie',
      'people': [
        {
          'id': 'jonathan',
          'at': 46,
          'pose': 'reach',
          'wears': 'suit',
          'facing': 'left',
          'color': 'olive',
        },
        {
          'id': 'count',
          'at': 72,
          'enters': 1,
          'wears': 'robe',
          'facing': 'left',
          'color': 'black',
          'skin': 'pale',
          'hair': 'beard',
          'hairColor': 'white',
          'size': 1.12,
        },
      ],
      'things': [
        {
          'id': 'mirror',
          'kind': 'mirror',
          'at': 24,
          'shows': 'jonathan',
          'size': 1.4,
        },
      ],
      'beats': [
        <String, Object?>{},
        {'focus': 'count'},
        <String, Object?>{},
        {'focus': 'count'},
        {'focus': 'mirror'},
      ],
    },
    'sentences': [
      'I had hung my shaving glass by the window, and was just beginning to shave.',
      'Suddenly I felt a hand on my shoulder, and heard the Count’s voice saying to me, “Good-morning.”',
      'I started, for it amazed me that I had not seen him, since the reflection of the glass covered the whole room behind me.',
      'This time there could be no error, for the man was close to me, and I could see him over my shoulder.',
      'But there was no reflection of him in the mirror!',
    ],
    'notes': [
      'Morning light. A small mirror hangs by the window.',
      'A hand lands on his shoulder. Someone is behind him.',
      'He should have seen this coming. The mirror shows the whole room.',
      'He checks twice. The man is right there.',
      'And the mirror shows an empty room.',
    ],
    'plain': [
      'I’d put my shaving mirror up by the window and had just started.',
      'I felt a hand on my shoulder, and the Count said good morning.',
      'I jumped. I should have seen him coming, because the mirror showed the whole room.',
      'I looked again, and he was definitely there, right behind me.',
      'But the mirror didn’t show him at all.',
    ],
    'closer': [
      'He’s a guest, and still at ease. The window matters: it’s full daylight.',
      'Touch comes before sight. Stoker lets us feel the Count first.',
      'Jonathan reasons like the solicitor he is, and blames himself before his host.',
      'He runs the test a second time, the way a careful witness would.',
      'The first proof in the book, given in one flat, frightened line.',
    ],
  },
  {
    'text':
        'This was startling, and, coming on the top of so many strange things, was beginning to increase that vague feeling of uneasiness which I always have when the Count is near.',
  },
];

const mirrorHints = [
  {
    'words': 'the Count',
    'kind': 'person',
    'title': 'Count Dracula',
    'text':
        'Your host. You met him last night at the castle door, where he asked you to come in freely.',
    'source': 'Chapter 2',
  },
  {
    'words': 'shaving glass',
    'kind': 'period',
    'title': 'Shaving glass',
    'thing': 'mirror',
    'text':
        'A small mirror for travelling. Later the Count calls it a foul bauble of man’s vanity, and throws it out of the window.',
    'source': 'Chapter 2',
  },
];
