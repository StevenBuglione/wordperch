const draculaCover = 'assets/welcome/dracula.jpg';

const homeTiles = [
  {
    'id': 'recap',
    'title': 'Previously on Dracula',
    'detail': 'Thirteen chapters in under a minute',
    'scene': {
      'place': 'castle',
      'hour': 'night',
      'weather': 'clear',
      'mood': 'eerie',
      'things': [
        {
          'id': 'coach',
          'kind': 'carriage',
          'at': 30,
          'depth': 'far',
          'color': 'black',
        },
      ],
    },
    'wide': true,
  },
  {
    'id': 'living',
    'title': 'Everyone so far',
    'detail': 'People, places and tension',
    'art': 'web',
  },
  {
    'id': 'person',
    'title': 'Mina Murray',
    'detail': 'How she’s changed',
    'art': 'person',
    'letter': 'M',
  },
  {'id': 'quiz', 'title': 'Quiz me', 'detail': 'Four questions', 'art': 'quiz'},
  {
    'id': 'whatif',
    'title': 'What if?',
    'detail': 'Change one decision',
    'art': 'fork',
  },
  {
    'id': 'deck',
    'title': 'Remember it',
    'detail': 'Six cards to swipe',
    'art': 'deck',
  },
  {
    'id': 'plan',
    'title': 'Finish it',
    'detail': 'Pick your minutes',
    'art': 'nights',
  },
  {
    'id': 'mixer',
    'title': 'What’s next',
    'detail': 'Mix a mood, get a book',
    'art': 'covers',
    'covers': [
      'assets/welcome/moby-dick.jpg',
      'assets/welcome/the-time-machine.jpg',
      'assets/welcome/the-picture-of-dorian-gray.jpg',
    ],
  },
  {
    'id': 'chat',
    'title': 'Ask anything',
    'detail': 'Answers you can touch',
    'art': 'quiz',
  },
];

const recapPages = [
  {
    'scene': 'castle',
    'chapters': 'Chapters 1 to 4',
    'title': 'The guest who couldn’t leave',
    'text':
        'Jonathan Harker travels to Transylvania to sell a house. His host casts no reflection, and every door in the castle is locked.',
  },
  {
    'scene': 'sea',
    'chapters': 'Chapter 7',
    'title': 'A ship with no crew',
    'text':
        'The Demeter runs aground at Whitby in a storm. Its captain is dead at the wheel. A huge dog leaps ashore and disappears.',
  },
  {
    'scene': 'shore',
    'chapters': 'Chapter 8',
    'title': 'Something on the cliff',
    'text':
        'Mina follows Lucy, sleepwalking, to the old churchyard. For a moment she sees something long and dark bending over her.',
  },
  {
    'scene': 'room',
    'chapters': 'Chapters 10 to 12',
    'title': 'Blood, and more blood',
    'text':
        'Lucy fades each night. Van Helsing fills her room with garlic flowers. Four men give her their blood, and it isn’t enough.',
  },
  {
    'scene': 'city',
    'chapters': 'Chapter 13',
    'title': 'A face in Piccadilly',
    'text':
        'Jonathan, home and married, sees a man in the crowd and turns white. He says the Count is here, and he has grown young.',
  },
];

const quizQuestions = [
  {
    'question': 'What does Jonathan notice while he’s shaving?',
    'options': [
      'The mirror is cracked',
      'The Count has no reflection',
      'His razor has gone',
      'Someone is singing',
    ],
    'answer': 1,
    'note':
        'The Count stands right behind him, but the glass shows an empty room. It’s in Chapter 2.',
  },
  {
    'question': 'What comes ashore from the Demeter?',
    'options': [
      'A single sailor',
      'Nothing at all',
      'A great dog',
      'A flock of birds',
    ],
    'answer': 2,
    'note':
        'It jumps from the bow and runs straight for the cliff, below the churchyard.',
  },
  {
    'question': 'How does Dr. Seward keep his diary?',
    'options': [
      'In shorthand',
      'In letters to a friend',
      'In a locked ledger',
      'On a phonograph',
    ],
    'answer': 3,
    'note':
        'He records it on wax cylinders. Mina is the one who writes in shorthand.',
  },
  {
    'question': 'Which of Lucy’s three suitors does she accept?',
    'options': [
      'Arthur Holmwood',
      'Dr. Seward',
      'Quincey Morris',
      'None of them',
    ],
    'answer': 0,
    'note':
        'All three propose on the same day, and all three stay her friends.',
  },
];

const deckCards = [
  {
    'kind': 'Person',
    'front': 'Who is Renfield?',
    'back':
        'Dr. Seward’s patient. He collects flies, then spiders, then birds, and he’s waiting for his “Master”.',
    'source': 'First met in Chapter 6',
  },
  {
    'kind': 'Place',
    'front': 'Why does Whitby matter?',
    'back':
        'It’s where Mina and Lucy spend the summer, and where the Demeter comes ashore.',
    'source': 'Chapters 6 to 8',
  },
  {
    'kind': 'Object',
    'front': 'What’s in the fifty boxes?',
    'back': 'Earth. They travel from the castle to England aboard the Demeter.',
    'source': 'Chapter 7',
  },
  {
    'kind': 'Word',
    'front': 'What is a solicitor?',
    'back':
        'A lawyer who handles property and contracts. It’s why Jonathan is sent to the Count at all.',
    'source': 'Chapter 1',
  },
  {
    'kind': 'Moment',
    'front': 'Who took the garlic flowers away?',
    'back':
        'Lucy’s mother. She found the smell stuffy and opened the window too.',
    'source': 'Chapter 11',
  },
  {
    'kind': 'Promise',
    'front': 'What did Jonathan ask Mina to do with his journal?',
    'back': 'Keep it, and read it only if some duty ever made her need to.',
    'source': 'Chapter 9',
  },
];

const minaLevels = [
  .15,
  .05,
  .1,
  .1,
  .7,
  1.0,
  .6,
  1.0,
  .8,
  .25,
  .3,
  .1,
  .9,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
  0,
];

const minaStates = [
  {
    'from': 1,
    'mood': 'A name in a journal',
    'note':
        'Jonathan writes to her every day. We know her only by how much he misses her.',
    'unease': .1,
  },
  {
    'from': 5,
    'mood': 'Practising for a life',
    'note':
        'She teaches, and she’s learning shorthand and typing so she can work beside Jonathan.',
    'unease': .12,
  },
  {
    'from': 7,
    'mood': 'Waiting for a letter',
    'note':
        'Whitby is lovely, and Jonathan has stopped writing. She watches the sea for both reasons.',
    'unease': .45,
  },
  {
    'from': 8,
    'mood': 'Running in the dark',
    'note':
        'She crosses the town at night, barefoot at the end, to bring Lucy home from the cliff.',
    'unease': .9,
  },
  {
    'from': 9,
    'mood': 'Married at a bedside',
    'note':
        'She finds Jonathan broken in Budapest, marries him, and seals his journal unread.',
    'unease': .4,
  },
  {
    'from': 13,
    'mood': 'Ready to open it',
    'note':
        'She has now seen the fear for herself. The sealed journal is starting to look like evidence.',
    'unease': .72,
  },
];

const forkChoices = [
  {'label': 'Mina reads the journal that night'},
  {'label': 'She hands it to Van Helsing'},
  {'label': 'She burns it for him'},
];

const forkEndings = [
  {
    'title': 'She knows before anyone',
    'story':
        'The word “Count” means something to Mina weeks earlier. When Lucy’s letters turn strange, she doesn’t write back. She takes the train.',
    'changes': [
      {
        'who': 'Lucy',
        'what': 'Has one friend in the room who understands the danger.',
      },
      {
        'who': 'Jonathan',
        'what': 'Learns he isn’t mad, and learns it from her.',
      },
      {'who': 'Van Helsing', 'what': 'Meets his best ally in Chapter 10.'},
    ],
  },
  {
    'title': 'The professor gets his proof',
    'story':
        'Van Helsing has a theory he’s embarrassed to say aloud. Now he has a witness, dates, and an address in England.',
    'changes': [
      {
        'who': 'Van Helsing',
        'what': 'Stops hinting and tells the others plainly.',
      },
      {
        'who': 'Seward',
        'what': 'Loses weeks of doubt, and looks at Renfield again.',
      },
      {'who': 'The Count', 'what': 'Is hunted before he has settled.'},
    ],
  },
  {
    'title': 'Nobody ever finds out',
    'story':
        'Jonathan sleeps better for a month. Then he sees the face in Piccadilly, and there’s nothing left to show that he ever told the truth.',
    'changes': [
      {
        'who': 'Jonathan',
        'what': 'Is alone with it, and starts to doubt himself.',
      },
      {'who': 'Mina', 'what': 'Has kept her promise and lost the only map.'},
      {'who': 'The Count', 'what': 'Couldn’t have asked for more.'},
    ],
  },
];

const moods = [
  {'id': 'dread', 'low': 'Gentle', 'high': 'Dread', 'color': 0xffff6a5a},
  {'id': 'heart', 'low': 'Cool head', 'high': 'Heartache', 'color': 0xffff8fb8},
  {'id': 'strange', 'low': 'Real life', 'high': 'Strange', 'color': 0xff8fb4ff},
  {
    'id': 'long',
    'low': 'One evening',
    'high': 'All winter',
    'color': 0xffffc36a,
  },
];

const _c = 'assets/welcome';
const nextBooks = [
  {
    'title': 'The Picture of Dorian Gray',
    'author': 'Oscar Wilde',
    'cover': '$_c/the-picture-of-dorian-gray.jpg',
    'dread': .72,
    'heart': .5,
    'strange': .75,
    'long': .4,
    'why':
        'Another charming man who doesn’t age. The horror happens in a drawing room.',
  },
  {
    'title': 'The Time Machine',
    'author': 'H. G. Wells',
    'cover': '$_c/the-time-machine.jpg',
    'dread': .62,
    'heart': .15,
    'strange': 1.0,
    'long': .08,
    'why':
        'A witness nobody believes, and something that only comes out after dark.',
  },
  {
    'title': 'Moby-Dick',
    'author': 'Herman Melville',
    'cover': '$_c/moby-dick.jpg',
    'dread': .6,
    'heart': .25,
    'strange': .45,
    'long': 1.0,
    'why':
        'If the Demeter was your favourite part, this is a whole book of that ship.',
  },
  {
    'title': 'The Call of the Wild',
    'author': 'Jack London',
    'cover': '$_c/the-call-of-the-wild.jpg',
    'dread': .45,
    'heart': .55,
    'strange': .2,
    'long': .08,
    'why': 'Snow, wolves and instinct, told in one breathless sitting.',
  },
  {
    'title': 'Pride and Prejudice',
    'author': 'Jane Austen',
    'cover': '$_c/pride-and-prejudice.jpg',
    'dread': .02,
    'heart': .6,
    'strange': 0.0,
    'long': .5,
    'why':
        'Lucy had three proposals in one day. Elizabeth’s arrive further apart, and funnier.',
  },
  {
    'title': 'A Room with a View',
    'author': 'E. M. Forster',
    'cover': '$_c/a-room-with-a-view.jpg',
    'dread': 0.0,
    'heart': .42,
    'strange': .05,
    'long': .28,
    'why':
        'After all that fog, some Italian sun and a very different open window.',
  },
  {
    'title': 'The Awakening',
    'author': 'Kate Chopin',
    'cover': '$_c/the-awakening.jpg',
    'dread': .28,
    'heart': .95,
    'strange': .1,
    'long': .15,
    'why':
        'Short and quietly shattering. A woman, the sea, and a life she didn’t choose.',
  },
  {
    'title': 'The Great Gatsby',
    'author': 'F. Scott Fitzgerald',
    'cover': '$_c/the-great-gatsby.jpg',
    'dread': .25,
    'heart': .82,
    'strange': .08,
    'long': .15,
    'why': 'A rich stranger buys a house, and nobody knows where he came from.',
  },
  {
    'title': 'The Age of Innocence',
    'author': 'Edith Wharton',
    'cover': '$_c/the-age-of-innocence.jpg',
    'dread': .08,
    'heart': .9,
    'strange': 0.0,
    'long': .55,
    'why': 'Everyone knows, and nobody will say it out loud.',
  },
  {
    'title': 'North and South',
    'author': 'Elizabeth Gaskell',
    'cover': '$_c/north-and-south.jpg',
    'dread': .15,
    'heart': .7,
    'strange': 0.0,
    'long': .88,
    'why': 'A slow, stubborn love story with smoke in its lungs.',
  },
];

const passage = {
  'text':
      '4 August.—Still fog, which the sunrise cannot pierce. I know there is sunrise because I am a sailor, why else I know not.',
  'mark': 'I know there is sunrise because I am a sailor',
  'source': 'Log of the Demeter, Chapter 7',
};
