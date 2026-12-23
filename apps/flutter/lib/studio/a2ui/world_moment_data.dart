const petrov = {
  'where': 'A bunker near Moscow',
  'setting': '26 September 1983, after midnight',
  'meter': {'label': 'Missiles on\nthe screen', 'of': 5, 'rising': true},
  'moments': [
    {
      'text': 'The computer says an American missile is coming.',
      'level': 1,
      'scene': {
        'place': 'cellar',
        'hour': 'night',
        'mood': 'tense',
        'color': 'red',
        'people': [
          {
            'id': 'officer',
            'at': 34,
            'pose': 'sit',
            'wears': 'uniform',
            'color': 'olive',
          },
        ],
        'things': [
          {'kind': 'chair', 'at': 31},
          {'id': 'desk', 'kind': 'desk', 'at': 66, 'size': .95},
          {
            'id': 'screen',
            'kind': 'computer',
            'on': 'desk',
            'at': 62,
            'size': 1.3,
          },
          {
            'id': 'phone',
            'kind': 'phone',
            'on': 'desk',
            'at': 84,
            'color': 'red',
            'size': 1.4,
          },
        ],
        'beats': [
          {'focus': 'screen'},
          {'focus': 'screen'},
          <String, Object?>{},
          {'focus': 'officer'},
          {'focus': 'phone'},
        ],
      },
    },
    {'text': 'Then four more.', 'level': 5},
    {'text': 'Radar on the ground sees nothing, but it’s too early for it to.'},
    {'text': 'The satellite system is new, and you know it has flaws.'},
    {
      'text':
          'If you report an attack, others have minutes to decide on firing back.',
    },
  ],
  'choices': ['Report a false alarm', 'Report an attack'],
  'after': {
    'same': 'Report a false alarm',
    'matched': 'You did what he did',
    'differed': 'You followed the rules. He didn’t',
    'what':
        'Stanislav Petrov called it a false alarm without being sure. A real attack, he reasoned, wouldn’t start with five missiles. The satellite had seen sunlight on high clouds.',
    'source':
        'Outside source · Petrov’s later interviews and published accounts',
    'scene': {
      'place': 'city',
      'hour': 'dawn',
      'mood': 'calm',
      'people': [
        {
          'id': 'officer',
          'at': 42,
          'pose': 'walk',
          'wears': 'uniform',
          'color': 'olive',
          'hair': 'cap',
        },
      ],
      'things': [
        {'kind': 'bird', 'at': 74, 'up': 90},
      ],
    },
  },
};

const _lander = {
  'kind': 'lander',
  'tall': 78,
  'color': 'grey',
  'parts': [
    {'tone': 'g', 'd': 'M-34 -46 H34 L38 -22 H-38 Z'},
    {
      'tone': 'n',
      'd':
          'M-34 -30 L-62 0 H-54 L-28 -24 Z M34 -30 L62 0 H54 L28 -24 Z M-6 -22 L-12 -8 H12 L6 -22 Z R-70 -3 24 4 2 R46 -3 24 4 2',
    },
    {'tone': 'c', 'd': 'M-28 -48 L-32 -76 L-14 -94 H14 L32 -76 L28 -48 Z'},
    {
      'tone': 'k',
      'd': 'M-20 -78 L-6 -80 L-8 -66 Z M20 -78 L6 -80 L8 -66 Z R-7 -62 14 14 2',
    },
  ],
};
const _earth = {
  'kind': 'earth',
  'tall': 26,
  'color': 'blue',
  'parts': [
    {'tone': 'a', 'd': 'O0 -50 50'},
    {
      'tone': 'w',
      'd':
          'M-44 -66 Q-10 -84 22 -72 Q-6 -62 -44 -66 Z M-30 -30 Q4 -46 42 -36 Q8 -22 -30 -30 Z',
    },
    {'tone': 'f', 'd': 'M-20 -58 Q2 -66 12 -52 Q2 -40 -14 -46 Z'},
  ],
};

const moonLanding = {
  'where': 'Just above the Moon',
  'setting': '20 July 1969',
  'meter': {'label': 'Seconds until you\nmust land or leave', 'of': 60},
  'moments': [
    {
      'text': 'An alarm flashes up: 1202. Houston says you’re still go.',
      'scene': {
        'place': 'cabin',
        'hour': 'night',
        'mood': 'tense',
        'color': 'navy',
        'people': [
          {
            'id': 'commander',
            'at': 40,
            'pose': 'reach',
            'wears': 'uniform',
            'color': 'white',
            'hair': 'hood',
            'hairColor': 'white',
          },
          {
            'id': 'pilot',
            'at': 18,
            'wears': 'uniform',
            'color': 'white',
            'hair': 'hood',
            'hairColor': 'white',
          },
        ],
        'things': [
          {'id': 'desk', 'kind': 'desk', 'at': 74, 'color': 'grey', 'size': .9},
          {
            'id': 'computer',
            'kind': 'computer',
            'on': 'desk',
            'at': 70,
            'size': 1.3,
          },
        ],
      },
    },
    {
      'text': 'The computer is flying you toward a crater full of boulders.',
      'scene': {
        'place': 'space',
        'sky': 'bare',
        'hour': 'night',
        'color': 'grey',
        'things': [
          {
            ..._lander,
            'id': 'lander',
            'at': 46,
            'to': 74,
            'size': .8,
            'up': 46,
            'moves': 1,
          },
          {..._earth, 'at': 12, 'up': 84},
          {'kind': 'rock', 'at': 20, 'color': 'grey'},
          {'kind': 'rock', 'at': 52, 'color': 'grey', 'size': 1.3},
          {'kind': 'rock', 'at': 86, 'color': 'grey', 'size': .8},
        ],
      },
    },
    {'text': 'Houston calls it: sixty seconds.', 'level': 60},
    {'text': 'Still no clear ground, and dust is starting to blow.'},
    {'text': 'Thirty seconds.', 'level': 30},
  ],
  'choices': ['Fly on by hand', 'Abort the landing'],
  'after': {
    'same': 'Fly on by hand',
    'matched': 'You did what Armstrong did',
    'differed': 'You turned back. Armstrong flew on',
    'what':
        'Neil Armstrong took over, skimmed past the crater and set down on smoother ground. Later, engineers worked out there’d been a little more fuel than the warning said.',
    'source': 'Outside source · NASA’s Apollo 11 transcript and mission report',
    'scene': {
      'place': 'space',
      'sky': 'bare',
      'hour': 'night',
      'color': 'grey',
      'people': [
        {
          'id': 'commander',
          'at': 28,
          'wears': 'uniform',
          'color': 'white',
          'hair': 'hood',
          'hairColor': 'white',
        },
      ],
      'things': [
        {..._lander, 'at': 66, 'size': 1.3},
        {..._earth, 'at': 24, 'up': 150},
        {'kind': 'flag', 'at': 41, 'size': .45, 'color': 'white'},
      ],
    },
  },
};

const _guests = [
  {'letter': 'Y', 'color': 0xffffc27a, 'pick': 0},
  {'letter': 'S', 'color': 0xff7ec8ff, 'pick': 2},
  {'letter': 'R', 'color': 0xffb9e58a, 'pick': 2},
];

const countRoom = {
  'place': 'London, Chapter 13',
  'question': 'Where will the Count strike next? Pick a place.',
  'later': 'We’ll open these again when everyone reaches the answer.',
  'guests': _guests,
  'places': [
    {'name': 'The asylum', 'why': 'Next to his house', 'x': .78, 'y': .62},
    {'name': 'Piccadilly', 'why': 'Seen there today', 'x': .47, 'y': .54},
    {'name': 'The heath', 'why': 'Children missing', 'x': .19, 'y': .4},
  ],
  'scene': {'place': 'city', 'hour': 'dusk', 'mood': 'eerie'},
};
const countNote = {
  'from': 'Sam',
  'page': 212,
  'theirs': 224,
  'total': 260,
  'passage': 'Beside the end of Chapter 13',
  'note':
      'I read this on the train and missed my stop. Tell me you saw it coming, because I didn’t.',
};

const foggRoom = {
  'place': 'Crossing America, Chapter 27',
  'question': 'What will hold Phileas Fogg up next? Pick one.',
  'later': 'We’ll open these again at the next station.',
  'guests': _guests,
  'places': [
    {'name': 'The bridge', 'why': 'It’s old and shaky', 'x': .8, 'y': .6},
    {'name': 'Mr. Fix', 'why': 'He’s still on board', 'x': .5, 'y': .46},
    {'name': 'The snow', 'why': 'More on the way', 'x': .18, 'y': .36},
  ],
  'scene': {
    'place': 'mountain',
    'hour': 'day',
    'weather': 'snow',
    'things': [
      {'kind': 'train', 'size': .7, 'at': 26, 'to': 52, 'moves': 1},
      {'kind': 'pine', 'at': 90, 'depth': 'far'},
    ],
  },
};
const foggNote = {
  'from': 'Sasha',
  'page': 212,
  'theirs': 224,
  'total': 260,
  'passage': 'Beside the page where the train stops',
  'note':
      'I counted the days he has left. Don’t do it. It’s much better if you don’t know.',
};
