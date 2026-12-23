const lies = [
  {
    'chapter': 2.0,
    'text': 'He says the servants have gone to bed. There are no servants.',
  },
  {
    'chapter': 2.4,
    'text': 'He never eats with Jonathan, and says he has dined already.',
    'caught': true,
  },
  {
    'chapter': 4.0,
    'text': 'He has Jonathan write letters home, dated weeks ahead.',
    'caught': true,
  },
  {
    'chapter': 4.35,
    'text': 'He goes out in Jonathan’s clothes, so others take the blame.',
    'caught': true,
  },
  {
    'chapter': 4.7,
    'text': 'He says Jonathan is free to go, then opens the door to wolves.',
    'caught': true,
  },
  {
    'chapter': 7.0,
    'text': 'The papers call his cargo common earth, for experiments.',
  },
];

const pictureHits = [
  {'chapter': 7.0, 'text': 'A touch of cruelty shows around the mouth.'},
  {'chapter': 8.0, 'text': 'He hides the picture behind a screen.'},
  {'chapter': 10.0, 'text': 'He locks it away in the old schoolroom.'},
  {
    'chapter': 11.0,
    'text': 'He holds up a mirror to compare his face with the painted one.',
  },
  {'chapter': 13.0, 'text': 'He lets Basil see what it has become.'},
  {'chapter': 20.0, 'text': 'He takes a knife to it.'},
];

const theoryClues = [
  {
    'id': 'house',
    'thing': 'door',
    'chapter': 2,
    'text': 'He’s buying a house near London, and practicing his English',
  },
  {
    'id': 'boxes',
    'thing': 'crate',
    'chapter': 7,
    'text': 'A ship arrives with no crew, carrying fifty boxes of earth',
  },
  {
    'id': 'dog',
    'thing': 'dog',
    'chapter': 7,
    'text': 'An immense dog leaps ashore and vanishes',
  },
  {
    'id': 'master',
    'thing': 'window',
    'chapter': 8,
    'text': 'Renfield says his Master is at hand',
  },
  {
    'id': 'marks',
    'thing': 'marks',
    'parts': [
      {'tone': 'c', 'd': 'M-60 -100 Q-30 -40 -44 0 H44 Q30 -40 60 -100 Z'},
      {'tone': 'r', 'd': 'O-9 -46 6 O9 -42 6'},
    ],
    'chapter': 8,
    'text': 'Lucy has two tiny marks on her throat',
  },
];

const theoryVerdict =
    'In Chapter 13 Jonathan sees him in Piccadilly, in broad daylight, and looking younger.';

const moodPassages = [
  {
    'scene': {
      'place': 'forest',
      'hour': 'dusk',
      'mood': 'eerie',
      'weather': 'fog',
      'things': [
        {'kind': 'carriage', 'at': 62, 'depth': 'far', 'size': .8},
      ],
    },
    'text':
        'Soon we were hemmed in with trees, which in places arched right over the roadway till we passed as through a tunnel.',
    'source': 'Dracula, Chapter 1',
  },
  {
    'scene': {
      'place': 'sea',
      'hour': 'night',
      'weather': 'storm',
      'mood': 'tense',
      'things': [
        {'kind': 'ship', 'at': 60, 'depth': 'far'},
      ],
    },
    'text':
        'Then without warning the tempest broke. With a rapidity which, at the time, seemed incredible, and even afterwards is impossible to realize, the whole aspect of nature at once became convulsed.',
    'source': 'Dracula, Chapter 7',
  },
  {
    'scene': {
      'place': 'cellar',
      'hour': 'night',
      'mood': 'warm',
      'things': [
        {'kind': 'door', 'at': 26},
        {'id': 'table', 'kind': 'table', 'at': 74, 'size': .8},
        {'kind': 'candle', 'on': 'table'},
      ],
    },
    'text':
        '…doors, doors, doors everywhere, and all locked and bolted. … The castle is a veritable prison, and I am a prisoner!',
    'source': 'Dracula, Chapter 2',
  },
  {
    'scene': {
      'place': 'shore',
      'hour': 'night',
      'weather': 'cloud',
      'mood': 'calm',
      'things': [
        {'kind': 'tower', 'at': 22, 'depth': 'far', 'size': .7},
      ],
    },
    'text':
        'There was a bright full moon, with heavy black, driving clouds, which threw the whole scene into a fleeting diorama of light and shade as they sailed across.',
    'source': 'Dracula, Chapter 8',
  },
];

const awayGaps = [
  {
    'away': 'A day',
    'scene': 'room',
    'title': 'Good evening',
    'text': 'Lucy is gone, and Van Helsing says this is only the beginning.',
    'button': 'Keep reading',
    'next': 'lift',
  },
  {
    'away': 'Two weeks',
    'scene': 'shore',
    'title': 'Where were we?',
    'text':
        'Four men gave Lucy their blood, and she still slipped away. Van Helsing knows more than he’s telling.',
    'people': ['Lucy', 'Van Helsing', 'Seward', 'Arthur'],
    'open': ['What made the two marks on her throat?'],
    'button': 'Pick up at Chapter 13',
    'next': 'lift',
  },
  {
    'away': 'Months',
    'scene': 'castle',
    'title': 'It’s been a while',
    'text':
        'A count from Transylvania came to England by sea. Jonathan escaped his castle. Lucy did not escape him.',
    'people': ['Mina', 'Jonathan', 'Lucy', 'Van Helsing', 'Seward'],
    'open': [
      'What made the two marks on her throat?',
      'Will Mina read Jonathan’s diary?',
    ],
    'button': 'Catch me up in two minutes',
    'next': 'recap',
  },
];

const keepLines = [
  'The castle is a veritable prison, and I am a prisoner!',
  'What manner of man is this, or what manner of creature is it in the semblance of man?',
  'No man knows, till he experiences it, what it is to feel his own life-blood drawn away into the veins of the woman he loves.',
];

const inkText =
    'Suddenly I felt a hand on my shoulder, and heard the Count’s voice saying to me, “Good-morning.” I started, for it amazed me that I had not seen him, since the reflection of the glass covered the whole room behind me. This time there could be no error, for the man was close to me, and I could see him over my shoulder. But there was no reflection of him in the mirror!';

const paperText =
    'Left Munich at 8:35 P. M., on 1st May, arriving at Vienna early next morning; should have arrived at 6:46, but train was an hour late. Buda-Pesth seems a wonderful place, from the glimpse which I got of it from the train and the little I could walk through the streets. … The impression I had was that we were leaving the West and entering the East; the most western of splendid bridges over the Danube, which is here of noble width and depth, took us among the traditions of Turkish rule.';

const paperMarks = [
  {
    'text': 'train was an hour late',
    'title': 'A man who trusts timetables',
    'note':
        'Jonathan notes every train to the minute. Keep an eye on what happens to him once the clocks stop helping.',
    'from': 'guess',
    'where': 'A way of reading it',
  },
  {
    'text': 'Buda-Pesth',
    'title': 'Budapest',
    'note':
        'An older spelling. Buda and Pest became one city in 1873, about 24 years before this book came out.',
    'from': 'outside',
    'where': 'History',
  },
  {
    'text': 'leaving the West and entering the East',
    'title': 'The first border he crosses',
    'note':
        'You highlighted a line about crossing over in Chapter 2 as well. This is where that idea starts.',
    'from': 'notes',
    'where': 'Your highlights',
  },
  {
    'text': 'bridges over the Danube',
    'title': 'The Chain Bridge, most likely',
    'note':
        'It opened in 1849 and was the first permanent bridge between Buda and Pest.',
    'from': 'outside',
    'where': 'History',
  },
];
