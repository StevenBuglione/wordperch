const earthSpan = {
  'from': 4.54e9,
  'to': 0,
  'unit': 'years ago',
  'last': 'Now',
  'lastNote': 'You, reading this',
  'hint': 'Scroll down, and watch for us.',
  'closing':
      'Every person who ever lived fits in about one dot of this screen.\n\nWells sends his Time Traveller 800,000 years ahead. On this scale, it’s one more dot.',
  'eras': [
    {
      'start': 4.44e9,
      'title': 'The Moon forms',
      'text':
          'Something the size of Mars hits the young Earth. The Moon starts out far closer, and huge in the sky.',
      'color': 'red',
      'scene': {
        'place': 'desert',
        'hour': 'dusk',
        'mood': 'tense',
        'color': 'red',
        'things': [
          {
            'kind': 'moon',
            'at': 60,
            'up': 48,
            'tall': 120,
            'color': 'orange',
            'parts': [
              {'tone': 'a', 'd': 'O0 -50 50'},
              {'tone': 'b', 'd': 'O-18 -62 10 O14 -34 13 O20 -72 7 O-20 -26 6'},
            ],
          },
        ],
      },
    },
    {
      'start': 3.95e9,
      'title': 'Oceans',
      'text':
          'The surface cools enough for water to stay. It rains, and keeps raining.',
      'color': 'navy',
      'scene': {
        'place': 'sea',
        'hour': 'dusk',
        'weather': 'storm',
        'mood': 'tense',
      },
    },
    {
      'start': 3.5e9,
      'title': 'Something is alive',
      'text':
          'Tiny single cells leave layered mounds in shallow water. We still have the rocks.',
      'color': 'teal',
      'scene': {
        'place': 'shore',
        'hour': 'dawn',
        'mood': 'eerie',
        'things': [
          {'kind': 'rock', 'at': 24},
          {'kind': 'rock', 'at': 46, 'size': .7},
          {'kind': 'rock', 'at': 74, 'size': 1.2},
        ],
      },
    },
    {
      'start': 2.9e9,
      'title': 'Still just cells',
      'text': 'Keep scrolling. Most of the story of life looks like this.',
      'color': 'olive',
      'scene': {
        'place': 'shore',
        'hour': 'dusk',
        'weather': 'cloud',
        'color': 'olive',
      },
    },
    {
      'start': 2.4e9,
      'title': 'Air you could breathe, almost',
      'text': 'Cells that live on sunlight begin to fill the sky with oxygen.',
      'color': 'blue',
      'scene': {'place': 'sea', 'hour': 'day', 'mood': 'calm'},
    },
    {
      'start': 1.7e9,
      'title': 'Bigger, stranger cells',
      'text': 'Cells with a nucleus. You’re made of these.',
      'color': 'purple',
      'scene': {'place': 'sea', 'hour': 'dawn', 'color': 'purple'},
    },
    {
      'start': 1.15e9,
      'title': 'A very long afternoon',
      'text':
          'Hundreds of millions of years with little to show for it. Then, ice.',
      'color': 'gold',
      'scene': {'place': 'desert', 'hour': 'dusk', 'mood': 'warm'},
    },
    {
      'start': 7.0e8,
      'title': 'The frozen Earth',
      'text': 'Ice reaches almost to the equator, maybe all the way.',
      'color': 'white',
      'scene': {
        'place': 'mountain',
        'hour': 'day',
        'weather': 'snow',
        'color': 'white',
      },
    },
    {
      'start': 5.2e8,
      'title': 'Animals, suddenly',
      'text': 'Eyes, shells, legs and teeth all turn up in the sea.',
      'color': 'teal',
      'scene': {
        'place': 'sea',
        'hour': 'day',
        'mood': 'joyful',
        'things': [
          {'kind': 'fish', 'at': 30, 'up': 6, 'size': 1.6},
          {'kind': 'fish', 'at': 66, 'up': -14, 'color': 'orange', 'size': 1.3},
        ],
      },
    },
    {
      'start': 3.6e8,
      'title': 'Forests',
      'text': 'Plants have left the water, and so have we, more or less.',
      'color': 'green',
      'scene': {'place': 'forest', 'hour': 'dawn', 'weather': 'fog'},
    },
    {
      'start': 1.9e8,
      'title': 'Dinosaurs',
      'text':
          'They’re here for about 165 million years. Watch how short that is.',
      'color': 'orange',
      'scene': {
        'place': 'hills',
        'hour': 'dusk',
        'mood': 'warm',
        'things': [
          {
            'kind': 'dinosaur',
            'at': 48,
            'tall': 84,
            'color': 'olive',
            'parts': [
              {
                'tone': 'b',
                'd':
                    'M-22 -34 L-24 0 H-12 L-10 -32 Z M14 -34 L14 0 H26 L26 -36 Z',
              },
              {
                'tone': 'a',
                'd':
                    'M-96 -20 Q-60 -58 -20 -58 Q12 -62 30 -56 Q44 -66 52 -92 Q56 -102 72 -98 Q82 -94 80 -88 L66 -86 Q60 -62 44 -40 Q34 -28 22 -26 L22 0 H10 L8 -26 H-14 L-16 0 H-28 L-28 -28 Q-58 -36 -96 -20 Z',
              },
              {'tone': 'k', 'd': 'O68 -93 1.8'},
            ],
          },
          {'kind': 'tree', 'at': 88, 'depth': 'far', 'size': 1.4},
        ],
      },
    },
  ],
};

const _baker = {
  'id': 'baker',
  'wears': 'apron',
  'color': 'teal',
  'hair': 'bun',
  'hairColor': 'brown',
};

const loafSpan = {
  'from': 0,
  'to': 26,
  'count': 'clock',
  'unit': 'hours since you started',
  'last': 'Bread',
  'lastNote': 'a day after you started',
  'hint': 'Scroll down through the whole day.',
  'closing':
      'Twenty-six hours, and your hands were busy for less than one of them.\n\nLet it cool before you cut it. That’s the hardest hour of all.',
  'eras': [
    {
      'start': 0.5,
      'title': 'Wake the starter',
      'text': 'Flour, water and a spoonful of old dough, before you go to bed.',
      'color': 'gold',
      'thing': 'bowl',
    },
    {
      'start': 2,
      'end': 9,
      'title': 'It works while you sleep',
      'text': 'Wild yeast eats the flour and fills the jar with bubbles.',
      'color': 'navy',
      'scene': {
        'place': 'kitchen',
        'hour': 'night',
        'things': [
          {'id': 't', 'kind': 'table', 'at': 50},
          {'kind': 'bowl', 'on': 't', 'at': 50, 'size': 1.4},
        ],
      },
    },
    {
      'start': 9.5,
      'title': 'Mix',
      'text': 'It should look too wet. Leave it that way.',
      'color': 'cream',
      'scene': {
        'place': 'kitchen',
        'hour': 'dawn',
        'mood': 'warm',
        'people': [
          {..._baker, 'at': 30, 'pose': 'reach'},
        ],
        'things': [
          {'id': 't', 'kind': 'table', 'at': 66},
          {'kind': 'bowl', 'on': 't', 'at': 52, 'size': 1.4},
          {'kind': 'egg', 'on': 't', 'at': 84, 'color': 'cream'},
        ],
      },
    },
    {
      'start': 10.5,
      'end': 14,
      'title': 'The slow rise',
      'text':
          'Stretch and fold it a few times, then let it be. It’s ready when it wobbles.',
      'color': 'orange',
      'scene': {
        'place': 'kitchen',
        'hour': 'day',
        'mood': 'joyful',
        'people': [
          {..._baker, 'at': 74, 'pose': 'think', 'facing': 'left'},
        ],
        'things': [
          {'id': 't', 'kind': 'table', 'at': 36},
          {'kind': 'bread', 'on': 't', 'at': 36, 'size': 1.5, 'color': 'cream'},
        ],
      },
    },
    {
      'start': 14.5,
      'title': 'Shape it',
      'text': 'Pull the skin tight, like making a bed.',
      'color': 'rose',
      'thing': 'bread',
    },
    {
      'start': 16,
      'end': 25,
      'title': 'A night in the cold',
      'text':
          'Nothing to see here. The cold holds the yeast back while the flavor builds.',
      'color': 'blue',
      'scene': {'place': 'cabin', 'hour': 'night', 'weather': 'snow'},
    },
    {
      'start': 25,
      'title': 'Fire',
      'text':
          'As hot as your oven goes, lid on. Most of the lift comes in the first few minutes.',
      'color': 'red',
      'thing': 'fire',
    },
  ],
};
