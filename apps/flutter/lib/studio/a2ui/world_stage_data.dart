Map<String, Object?> _in(
  String id,
  String room,
  num x,
  num y, [
  String pose = 'stand',
  bool left = false,
]) => {
  'id': id,
  'room': room,
  'x': x,
  'y': y,
  'pose': pose,
  if (left) 'facing': 'left',
};

const stageRooms = [
  {
    'id': 'bedroom',
    'name': 'Lucy’s room',
    'x': 0,
    'y': 0,
    'w': 100,
    'h': 52,
    'tint': 'plum',
    'things': [
      {'kind': 'bed', 'x': 22, 'y': 26, 'color': 'red'},
      {'kind': 'window', 'x': 78, 'leaves': 2},
      {
        'kind': 'broken window',
        'x': 78,
        'enters': 2,
        'hangs': true,
        'color': 'cream',
        'parts': [
          {'tone': 'a', 'd': 'R-40 -100 80 100 2'},
          {'tone': 'k', 'd': 'R-35 -95 70 90 1'},
          {
            'tone': 'y',
            'd':
                'M-35 -95 H35 V-70 L16 -82 L6 -64 L-8 -84 L-20 -60 Z M-35 -5 V-34 L-16 -22 L-4 -36 L8 -16 L22 -30 L35 -20 V-5 Z',
          },
        ],
      },
      {'kind': 'picture', 'x': 46},
      {'kind': 'flowers', 'x': 45, 'y': 34, 'color': 'white', 'leaves': 3},
      {'kind': 'candle', 'x': 96, 'y': 34, 'size': 1.2},
    ],
  },
  {
    'id': 'dining',
    'name': 'Dining room, downstairs',
    'x': 10,
    'y': 57,
    'w': 80,
    'h': 43,
    'tint': 'brown',
    'things': [
      {'kind': 'table', 'x': 50, 'y': 34},
      {'kind': 'bottle', 'x': 46, 'y': 34, 'up': 42},
      {'kind': 'cup', 'x': 58, 'y': 34, 'up': 42},
      {'kind': 'clock', 'x': 86},
    ],
  },
];
const stageDoors = [
  {'from': 'bedroom', 'to': 'dining'},
];
const stagePeople = [
  {
    'id': 'lucy',
    'name': 'Lucy',
    'wears': 'dress',
    'color': 'white',
    'hair': 'long',
    'hairColor': 'gold',
  },
  {
    'id': 'mother',
    'name': 'Mrs. Westenra',
    'wears': 'dress',
    'color': 'purple',
    'hair': 'bun',
    'hairColor': 'grey',
  },
  {'id': 'wolf', 'name': 'A wolf', 'kind': 'dog', 'color': 'grey', 'size': 1.4},
  {'id': 'maid1', 'wears': 'dress', 'color': 'navy', 'hair': 'bun'},
  {
    'id': 'maid2',
    'wears': 'dress',
    'color': 'grey',
    'hair': 'bun',
    'hairColor': 'orange',
  },
  {'id': 'maid3', 'wears': 'dress', 'color': 'navy', 'hair': 'cap'},
  {
    'id': 'maid4',
    'wears': 'dress',
    'color': 'grey',
    'hair': 'bun',
    'hairColor': 'brown',
  },
];

final _asleep = [
  _in('maid1', 'dining', 16, 40, 'lie'),
  _in('maid2', 'dining', 20, 88, 'lie'),
  _in('maid3', 'dining', 84, 62, 'lie', true),
  _in('maid4', 'dining', 76, 94, 'lie', true),
];

final stageBeats = [
  {
    'label': 'Midnight',
    'detail': '17 Sept',
    'title': 'Lucy can’t sleep',
    'text':
        'She’s alone and afraid of the flapping at her window. Her mother hears her, and comes in.',
    'who': [
      _in('lucy', 'bedroom', 30, 58),
      _in('mother', 'bedroom', 74, 74, 'stand', true),
    ],
  },
  {
    'label': 'Company',
    'detail': 'Her mother stays',
    'title': 'Side by side',
    'text':
        'Mrs. Westenra gets into the bed. For a little while, they’re both less frightened.',
    'who': [
      _in('lucy', 'bedroom', 18, 60, 'sit'),
      _in('mother', 'bedroom', 42, 60, 'sit', true),
    ],
  },
  {
    'label': 'The window',
    'detail': 'Glass everywhere',
    'title': 'A head through the glass',
    'text': 'The window smashes. In the gap is the head of a great grey wolf.',
    'who': [
      _in('lucy', 'bedroom', 16, 64),
      _in('mother', 'bedroom', 42, 64, 'reach'),
      _in('wolf', 'bedroom', 80, 30, 'stand', true),
    ],
  },
  {
    'label': 'The flowers',
    'detail': 'The garlic is torn off',
    'title': 'Her mother falls',
    'text':
        'Mrs. Westenra clutches at the garlic flowers, tears them from Lucy’s neck, and dies of fright.',
    'who': [
      _in('lucy', 'bedroom', 20, 66, 'kneel'),
      _in('mother', 'bedroom', 56, 66, 'lie'),
    ],
  },
  {
    'label': 'The maids',
    'detail': 'Four of them',
    'title': 'Help arrives',
    'text':
        'Four maids run in, terrified. Lucy sends them down to the dining room for a glass of wine each.',
    'who': [
      _in('lucy', 'bedroom', 12, 78),
      _in('mother', 'bedroom', 34, 54, 'lie'),
      _in('maid1', 'bedroom', 58, 58, 'stand', true),
      _in('maid2', 'bedroom', 70, 76, 'reach', true),
      _in('maid3', 'bedroom', 82, 58, 'stand', true),
      _in('maid4', 'bedroom', 93, 76, 'stand', true),
    ],
  },
  {
    'label': 'Downstairs',
    'detail': 'Too quiet',
    'room': 'dining',
    'title': 'Nobody answers',
    'text':
        'Lucy goes to look. All four are asleep on the floor. The wine smells of laudanum.',
    'who': [
      _in('lucy', 'dining', 50, 80, 'reach'),
      _in('mother', 'bedroom', 34, 54, 'lie'),
      ..._asleep,
    ],
  },
  {
    'label': 'Alone',
    'detail': 'She writes it down',
    'room': 'bedroom',
    'title': 'Nobody is coming',
    'text':
        'Back in her room with the window open, she writes everything down and hides the paper in her dress.',
    'who': [
      _in('lucy', 'bedroom', 76, 70, 'sit'),
      _in('mother', 'bedroom', 34, 54, 'lie'),
      ..._asleep,
    ],
  },
];

const stageRoomsTwo = [
  {
    'id': 'deck',
    'name': 'On deck',
    'x': 0,
    'y': 0,
    'w': 100,
    'h': 48,
    'tint': 'navy',
    'things': [
      {'kind': 'barrel', 'x': 30, 'y': 66, 'size': 1.15},
      {'kind': 'crate', 'x': 8, 'y': 26},
      {'kind': 'lantern', 'x': 92, 'y': 20, 'size': 1.2},
      {'kind': 'flag', 'x': 60, 'y': 8},
    ],
  },
  {
    'id': 'galley',
    'name': 'The galley',
    'x': 0,
    'y': 53,
    'w': 42,
    'h': 47,
    'tint': 'orange',
    'things': [
      {'kind': 'fire', 'x': 22, 'y': 26, 'size': .7},
      {'kind': 'barrel', 'x': 80, 'y': 30, 'color': 'brown'},
    ],
  },
  {
    'id': 'cabin',
    'name': 'The cabin',
    'x': 45,
    'y': 53,
    'w': 55,
    'h': 47,
    'tint': 'teal',
    'things': [
      {'kind': 'table', 'x': 50, 'y': 40},
      {'kind': 'bottle', 'x': 40, 'y': 40, 'up': 42},
      {'kind': 'lamp', 'x': 62, 'y': 40, 'up': 42, 'size': .8},
      {'kind': 'window', 'x': 86},
    ],
  },
];
const stageDoorsTwo = [
  {'from': 'deck', 'to': 'galley'},
  {'from': 'deck', 'to': 'cabin'},
];
const stagePeopleTwo = [
  {
    'id': 'jim',
    'name': 'Jim',
    'child': true,
    'color': 'blue',
    'hairColor': 'orange',
  },
  {
    'id': 'silver',
    'name': 'Silver',
    'wears': 'coat',
    'color': 'navy',
    'hair': 'hat',
  },
  {'id': 'dick', 'name': 'Dick', 'color': 'cream', 'hair': 'cap'},
  {'id': 'hands', 'name': 'Hands', 'color': 'red', 'hair': 'cap'},
  {
    'id': 'livesey',
    'name': 'Livesey',
    'wears': 'coat',
    'color': 'black',
    'hairColor': 'white',
  },
  {
    'id': 'smollett',
    'name': 'Smollett',
    'wears': 'uniform',
    'color': 'blue',
    'hair': 'hat',
  },
  {
    'id': 'squire',
    'name': 'Squire',
    'wears': 'coat',
    'color': 'red',
    'hairColor': 'brown',
  },
];

final _below = [
  _in('livesey', 'cabin', 14, 62),
  _in('squire', 'cabin', 50, 92, 'sit'),
  _in('smollett', 'cabin', 86, 62, 'think', true),
];

final stageBeatsTwo = [
  {
    'label': 'Sundown',
    'detail': 'Chapter 11',
    'room': 'deck',
    'title': 'Jim wants an apple',
    'text':
        'The barrel is almost empty, so he climbs right in. The ship rocks him half asleep.',
    'who': [
      _in('jim', 'deck', 46, 66, 'reach', true),
      _in('silver', 'galley', 50, 70),
      ..._below,
    ],
  },
  {
    'label': 'Company',
    'detail': 'Someone heavy sits down',
    'room': 'deck',
    'title': 'A voice he knows',
    'text':
        'Long John Silver leans on the barrel. He doesn’t know who’s inside it.',
    'who': [
      _in('jim', 'deck', 30, 50, 'sit'),
      _in('silver', 'deck', 50, 74),
      _in('dick', 'deck', 72, 74, 'stand', true),
      ..._below,
    ],
  },
  {
    'label': 'The plan',
    'detail': 'Hands wants to know when',
    'room': 'deck',
    'title': 'Wait, says Silver',
    'text':
        'Let the honest men find the treasure and load it. Then take the ship.',
    'who': [
      _in('jim', 'deck', 30, 50, 'sit'),
      _in('silver', 'deck', 50, 74, 'think'),
      _in('dick', 'deck', 72, 80, 'stand', true),
      _in('hands', 'deck', 90, 62, 'reach', true),
      ..._below,
    ],
  },
  {
    'label': 'Almost found',
    'detail': 'Rum, not apples',
    'room': 'deck',
    'title': 'Dick goes for rum instead',
    'text':
        'Silver asks for an apple. Hands says no, have rum. Inside the barrel, Jim breathes again.',
    'who': [
      _in('jim', 'deck', 30, 50, 'sit'),
      _in('silver', 'deck', 50, 74),
      _in('dick', 'galley', 56, 66, 'reach'),
      _in('hands', 'deck', 74, 74, 'stand', true),
      ..._below,
    ],
  },
  {
    'label': 'Land ho',
    'detail': 'Everyone runs forward',
    'room': 'deck',
    'title': 'Saved by an island',
    'text':
        'The lookout shouts, the crew rush to the bow, and Jim slips out behind them.',
    'who': [
      _in('jim', 'deck', 16, 82),
      _in('silver', 'deck', 62, 60, 'reach'),
      _in('dick', 'deck', 78, 78, 'reach'),
      _in('hands', 'deck', 92, 60, 'reach'),
      ..._below,
    ],
  },
  {
    'label': 'The cabin',
    'detail': 'Chapter 12',
    'room': 'cabin',
    'title': 'Jim tells them everything',
    'text':
        'The doctor, the squire and the captain listen. Now they know who they can’t trust.',
    'who': [
      _in('jim', 'cabin', 30, 92, 'reach'),
      _in('livesey', 'cabin', 12, 58),
      _in('squire', 'cabin', 62, 92, 'sit', true),
      _in('smollett', 'cabin', 88, 62, 'think', true),
      _in('silver', 'deck', 62, 60),
      _in('dick', 'deck', 78, 78),
      _in('hands', 'deck', 92, 60),
    ],
  },
];
