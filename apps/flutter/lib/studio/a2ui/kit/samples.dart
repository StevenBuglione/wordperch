const sceneSamples = <Map<String, Object?>>[
  {
    'scene': {
      'place': 'room',
      'hour': 'dawn',
      'mood': 'eerie',
      'people': [
        {
          'id': 'jonathan',
          'at': 44,
          'pose': 'reach',
          'wears': 'suit',
          'facing': 'left',
          'color': 'olive',
        },
        {
          'id': 'count',
          'at': 70,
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
          'at': 22,
          'shows': 'jonathan',
          'size': 1.5,
        },
        {'kind': 'candle', 'at': 88, 'on': 'table'},
        {'id': 'table', 'kind': 'table', 'at': 88, 'size': .8},
      ],
      'beats': [
        {'text': 'Jonathan is shaving at the window.'},
        {'text': 'Someone is standing right behind him.'},
        {'text': 'The mirror only shows one man.', 'focus': 'mirror'},
      ],
    },
  },
  {
    'scene': {
      'place': 'hall',
      'hour': 'night',
      'mood': 'warm',
      'people': [
        {
          'id': 'elizabeth',
          'at': 30,
          'wears': 'dress',
          'hair': 'bun',
          'color': 'cream',
          'pose': 'think',
        },
        {
          'id': 'darcy',
          'at': 68,
          'wears': 'coat',
          'color': 'navy',
          'facing': 'left',
        },
        {
          'id': 'bingley',
          'at': 84,
          'wears': 'coat',
          'color': 'olive',
          'facing': 'left',
          'depth': 'far',
        },
        {
          'id': 'jane',
          'at': 52,
          'wears': 'dress',
          'color': 'rose',
          'hair': 'bun',
          'depth': 'far',
        },
      ],
      'things': [
        {'kind': 'chair', 'at': 14},
        {'kind': 'candle', 'at': 92, 'up': 60},
      ],
      'beats': [
        {'text': 'At the ball, Mr. Darcy won’t dance.'},
        {'text': 'Elizabeth hears every word.', 'focus': 'elizabeth'},
      ],
    },
  },
  {
    'scene': {
      'place': 'shore',
      'hour': 'day',
      'weather': 'cloud',
      'people': [
        {
          'id': 'darwin',
          'at': 42,
          'pose': 'kneel',
          'wears': 'coat',
          'hair': 'beard',
          'hairColor': 'grey',
          'color': 'brown',
        },
      ],
      'things': [
        {'kind': 'bird', 'at': 66, 'color': 'brown', 'size': 1.3},
        {'kind': 'bird', 'at': 82, 'up': 34, 'color': 'black', 'on': ''},
        {'kind': 'rock', 'at': 82},
        {'kind': 'ship', 'at': 18, 'depth': 'far', 'size': .5},
      ],
    },
    'title': 'Small differences, noticed one at a time',
  },
  {
    'scene': {
      'place': 'kitchen',
      'hour': 'day',
      'mood': 'joyful',
      'people': [
        {
          'id': 'cook',
          'at': 34,
          'wears': 'apron',
          'hair': 'bun',
          'pose': 'reach',
          'color': 'teal',
          'holds': 'knife',
        },
      ],
      'things': [
        {'id': 'table', 'kind': 'table', 'at': 64, 'size': 1.05},
        {'kind': 'pot', 'on': 'table', 'at': 58},
        {'kind': 'bread', 'on': 'table', 'at': 76},
        {'kind': 'egg', 'on': 'table', 'at': 88},
      ],
    },
    'title': 'Start with the onions',
  },
  {
    'scene': {
      'place': 'sea',
      'hour': 'night',
      'weather': 'storm',
      'mood': 'tense',
      'things': [
        {'kind': 'ship', 'at': 46},
      ],
    },
    'title': 'A ship comes in with nobody at the wheel',
  },
  {
    'scene': {
      'place': 'street',
      'hour': 'dusk',
      'weather': 'fog',
      'people': [
        {
          'id': 'holmes',
          'at': 38,
          'to': 52,
          'pose': 'walk',
          'wears': 'coat',
          'hair': 'cap',
          'color': 'brown',
        },
      ],
      'things': [
        {'kind': 'carriage', 'at': 72, 'depth': 'far', 'size': 1.2},
        {'kind': 'lantern', 'at': 16, 'up': 70},
      ],
    },
    'title': 'Baker Street, a little after six',
  },
  {
    'scene': {
      'place': 'forest',
      'hour': 'day',
      'weather': 'snow',
      'people': [
        {
          'id': 'girl',
          'at': 46,
          'child': true,
          'wears': 'dress',
          'hair': 'hood',
          'color': 'red',
          'pose': 'walk',
        },
      ],
      'things': [
        {
          'kind': 'dog',
          'at': 78,
          'color': 'grey',
          'facing': 'left',
          'size': 1.3,
        },
      ],
    },
    'title': 'She was told to stay on the path',
  },
  {
    'scene': {
      'place': 'workshop',
      'hour': 'day',
      'people': [
        {
          'id': 'marie',
          'at': 40,
          'wears': 'dress',
          'color': 'black',
          'hair': 'bun',
          'pose': 'reach',
        },
      ],
      'things': [
        {'id': 'table', 'kind': 'table', 'at': 68},
        {'kind': 'flask', 'on': 'table', 'at': 56},
        {'kind': 'microscope', 'on': 'table', 'at': 74},
        {'kind': 'flask', 'on': 'table', 'at': 88, 'color': 'gold'},
      ],
    },
    'title': 'Four years, one small dish',
  },
  {
    'scene': {
      'place': 'field',
      'hour': 'dusk',
      'mood': 'warm',
      'people': [
        {
          'id': 'a',
          'at': 40,
          'wears': 'simple',
          'hair': 'hat',
          'color': 'blue',
          'pose': 'sit',
        },
        {
          'id': 'b',
          'at': 58,
          'wears': 'simple',
          'color': 'brown',
          'pose': 'sit',
          'facing': 'left',
          'skin': 'brown',
        },
      ],
      'things': [
        {'kind': 'fire', 'at': 49, 'size': .7},
        {
          'kind': 'kite',
          'at': 78,
          'up': 90,
          'tall': 34,
          'parts': [
            {'tone': 'r', 'd': 'M0 -100 L30 -60 L0 0 L-30 -60 Z'},
            {'tone': 'c', 'd': 'M0 -100 L30 -60 L0 -60 Z'},
            {'tone': 'w', 'd': 'M-1 0 Q14 30 -4 56 L-1 57 Q18 30 2 0 Z'},
          ],
        },
      ],
    },
    'title': 'The kite isn’t in our set. Its shape was described in text.',
  },
];
