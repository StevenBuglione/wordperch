typedef Scene = Map<String, Object?>;

Scene _m(
  int chapter,
  String title,
  String note,
  Scene scene,
  List<String> who,
) => {
  'chapter': chapter,
  'title': title,
  'note': note,
  'scene': scene,
  'who': who,
};

const _count = {
  'id': 'count',
  'wears': 'robe',
  'color': 'black',
  'skin': 'pale',
  'hair': 'beard',
  'size': 1.1,
};
const _jonathan = {'id': 'jonathan', 'wears': 'suit', 'color': 'olive'};
const _lucy = {
  'id': 'lucy',
  'wears': 'dress',
  'color': 'white',
  'hair': 'long',
  'hairColor': 'gold',
};
const _mina = {
  'id': 'mina',
  'wears': 'dress',
  'color': 'teal',
  'hair': 'bun',
  'hairColor': 'brown',
};
const _seward = {'id': 'seward', 'wears': 'suit', 'color': 'grey'};
const _helsing = {
  'id': 'helsing',
  'wears': 'coat',
  'color': 'brown',
  'hair': 'beard',
  'hairColor': 'orange',
};

const loomPeople = [
  {'id': 'renfield', 'name': 'Renfield'},
  {'id': 'seward', 'name': 'Seward'},
  {'id': 'quincey', 'name': 'Quincey'},
  {'id': 'arthur', 'name': 'Arthur'},
  {'id': 'helsing', 'name': 'Van Helsing'},
  {'id': 'lucy', 'name': 'Lucy', 'gone': 13},
  {'id': 'mina', 'name': 'Mina'},
  {'id': 'jonathan', 'name': 'Jonathan'},
  {'id': 'count', 'name': 'The Count', 'dark': true},
];

final loomMoments = [
  _m(
    2,
    'The Count’s guest',
    'Two threads meet, and only one of them can leave.',
    const {
      'place': 'castle',
      'hour': 'night',
      'mood': 'eerie',
      'people': [
        {..._jonathan, 'at': 34},
        {..._count, 'at': 66, 'hairColor': 'white', 'facing': 'left'},
      ],
    },
    ['jonathan', 'count'],
  ),
  _m(
    5,
    'Three proposals',
    'Three friends love Lucy. She chooses Arthur, and all four stay close.',
    const {
      'place': 'garden',
      'hour': 'day',
      'mood': 'joyful',
      'people': [
        {..._lucy, 'at': 50},
        {
          'id': 'arthur',
          'at': 66,
          'wears': 'suit',
          'color': 'navy',
          'facing': 'left',
        },
        {..._seward, 'at': 26},
        {
          'id': 'quincey',
          'at': 82,
          'wears': 'coat',
          'color': 'brown',
          'hair': 'hat',
          'facing': 'left',
        },
      ],
    },
    ['lucy', 'arthur', 'seward', 'quincey'],
  ),
  _m(
    6,
    'The man who eats flies',
    'Dr. Seward studies a patient who seems to be waiting for someone.',
    const {
      'place': 'cellar',
      'hour': 'dusk',
      'mood': 'tense',
      'people': [
        {
          'id': 'renfield',
          'at': 62,
          'pose': 'kneel',
          'wears': 'simple',
          'color': 'cream',
          'facing': 'left',
        },
        {..._seward, 'at': 30, 'pose': 'think'},
      ],
    },
    ['renfield', 'seward'],
  ),
  _m(
    8,
    'On the cliff',
    'The night Mina, Lucy and the Count are in the same place.',
    const {
      'place': 'shore',
      'hour': 'night',
      'mood': 'eerie',
      'people': [
        {..._lucy, 'at': 58, 'pose': 'sit'},
        {
          ..._count,
          'at': 72,
          'hairColor': 'white',
          'pose': 'bow',
          'facing': 'left',
        },
        {..._mina, 'at': 16, 'pose': 'walk'},
      ],
      'things': [
        {'kind': 'grave', 'at': 40, 'depth': 'far'},
        {'kind': 'grave', 'at': 88},
      ],
    },
    ['mina', 'lucy', 'count'],
  ),
  _m(
    9,
    'A wedding far away',
    'Mina finds Jonathan ill in Budapest, and marries him at his bedside.',
    const {
      'place': 'room',
      'hour': 'dawn',
      'mood': 'warm',
      'people': [
        {..._mina, 'at': 34},
        {..._jonathan, 'at': 66, 'pose': 'sit', 'facing': 'left'},
      ],
      'things': [
        {'kind': 'bed', 'at': 70},
        {'kind': 'flowers', 'at': 14},
      ],
    },
    ['mina', 'jonathan'],
  ),
  _m(
    10,
    'The first transfusion',
    'Van Helsing joins the story. From here, almost every thread bends toward Lucy.',
    const {
      'place': 'room',
      'hour': 'night',
      'mood': 'tense',
      'people': [
        {..._helsing, 'at': 28, 'pose': 'reach'},
        {..._seward, 'at': 12},
        {
          'id': 'arthur',
          'at': 86,
          'wears': 'suit',
          'color': 'navy',
          'facing': 'left',
        },
      ],
      'things': [
        {'id': 'bed', 'kind': 'bed', 'at': 60, 'color': 'white'},
        {'kind': 'lamp', 'at': 44, 'up': 60},
      ],
    },
    ['lucy', 'seward', 'helsing', 'arthur'],
  ),
  _m(
    12,
    'Lucy’s last night',
    'Everyone who loved her is in the room. Here her thread ends.',
    const {
      'place': 'room',
      'hour': 'dawn',
      'mood': 'sad',
      'people': [
        {
          'id': 'arthur',
          'at': 32,
          'pose': 'kneel',
          'wears': 'suit',
          'color': 'navy',
        },
        {..._helsing, 'at': 86, 'facing': 'left'},
        {..._seward, 'at': 14, 'pose': 'bow'},
      ],
      'things': [
        {'kind': 'bed', 'at': 60, 'color': 'white'},
        {'kind': 'candle', 'at': 92, 'up': 50},
      ],
    },
    ['lucy', 'seward', 'helsing', 'arthur', 'quincey'],
  ),
  _m(
    13,
    'A face in Piccadilly',
    'Jonathan sees the Count again, on an ordinary London street.',
    const {
      'place': 'street',
      'hour': 'day',
      'weather': 'cloud',
      'people': [
        {..._mina, 'at': 24},
        {..._jonathan, 'at': 38, 'pose': 'reach'},
        {..._count, 'at': 78, 'depth': 'far', 'hairColor': 'black'},
      ],
      'things': [
        {'kind': 'carriage', 'at': 60, 'depth': 'far'},
      ],
    },
    ['mina', 'jonathan', 'count'],
  ),
];

const _lizzy = {
  'id': 'elizabeth',
  'wears': 'dress',
  'color': 'cream',
  'hair': 'bun',
  'hairColor': 'brown',
};
const _darcy = {'id': 'darcy', 'wears': 'coat', 'color': 'navy'};
const _wickham = {'id': 'wickham', 'wears': 'uniform', 'color': 'red'};
const _lydia = {
  'id': 'lydia',
  'wears': 'dress',
  'color': 'rose',
  'hair': 'long',
  'hairColor': 'brown',
};

const loomPeopleTwo = [
  {'id': 'charlotte', 'name': 'Charlotte'},
  {'id': 'jane', 'name': 'Jane'},
  {'id': 'bingley', 'name': 'Bingley'},
  {'id': 'elizabeth', 'name': 'Elizabeth'},
  {'id': 'darcy', 'name': 'Darcy'},
  {'id': 'wickham', 'name': 'Wickham'},
  {'id': 'lydia', 'name': 'Lydia'},
];

final loomMomentsTwo = [
  _m(
    3,
    'Not handsome enough',
    'At the ball, Darcy won’t dance with Elizabeth, and she hears why.',
    const {
      'place': 'hall',
      'hour': 'night',
      'mood': 'warm',
      'people': [
        {..._lizzy, 'at': 26, 'pose': 'think'},
        {..._darcy, 'at': 72, 'facing': 'left'},
        {
          'id': 'jane',
          'at': 48,
          'depth': 'far',
          'wears': 'dress',
          'color': 'rose',
          'hair': 'bun',
          'hairColor': 'gold',
        },
        {
          'id': 'bingley',
          'at': 58,
          'depth': 'far',
          'wears': 'coat',
          'color': 'olive',
          'facing': 'left',
        },
      ],
    },
    ['elizabeth', 'darcy', 'jane', 'bingley'],
  ),
  _m(
    16,
    'A charming officer',
    'Wickham tells Elizabeth a story about Darcy. She believes all of it.',
    const {
      'place': 'room',
      'hour': 'dusk',
      'people': [
        {..._lizzy, 'at': 34, 'pose': 'sit'},
        {..._wickham, 'at': 64, 'facing': 'left'},
      ],
      'things': [
        {'kind': 'chair', 'at': 32},
        {'kind': 'candle', 'at': 86, 'up': 50},
      ],
    },
    ['elizabeth', 'wickham'],
  ),
  _m(
    22,
    'Charlotte’s surprise',
    'Her closest friend accepts Mr. Collins. Elizabeth can’t hide what she thinks.',
    const {
      'place': 'garden',
      'hour': 'day',
      'weather': 'cloud',
      'people': [
        {..._lizzy, 'at': 38, 'pose': 'think'},
        {
          'id': 'charlotte',
          'at': 62,
          'wears': 'dress',
          'color': 'olive',
          'hair': 'bun',
          'hairColor': 'brown',
          'facing': 'left',
        },
      ],
    },
    ['elizabeth', 'charlotte'],
  ),
  _m(
    34,
    'The wrong proposal',
    'Darcy says he loves her, and insults her family on the way. She says no.',
    const {
      'place': 'study',
      'hour': 'dusk',
      'mood': 'tense',
      'people': [
        {..._darcy, 'at': 38},
        {..._lizzy, 'at': 66, 'facing': 'left'},
      ],
    },
    ['elizabeth', 'darcy'],
  ),
  _m(
    43,
    'His house in the sun',
    'She visits Pemberley as a tourist. He comes home a day early.',
    const {
      'place': 'river',
      'hour': 'day',
      'mood': 'joyful',
      'people': [
        {..._lizzy, 'at': 34},
        {..._darcy, 'at': 70, 'pose': 'bow', 'facing': 'left'},
      ],
      'things': [
        {
          'kind': 'house',
          'at': 52,
          'depth': 'far',
          'size': 1.3,
          'color': 'cream',
        },
      ],
    },
    ['elizabeth', 'darcy'],
  ),
  _m(
    46,
    'Two letters at once',
    'Lydia has run away with Wickham. Elizabeth tells Darcy everything.',
    const {
      'place': 'village',
      'hour': 'night',
      'mood': 'tense',
      'people': [
        {..._wickham, 'at': 58, 'pose': 'walk'},
        {..._lydia, 'at': 40, 'pose': 'walk'},
      ],
      'things': [
        {'kind': 'carriage', 'at': 82},
      ],
    },
    ['lydia', 'wickham'],
  ),
  _m(
    55,
    'Bingley comes back',
    'He asks Jane at last, and she says yes.',
    const {
      'place': 'room',
      'hour': 'day',
      'mood': 'joyful',
      'people': [
        {
          'id': 'bingley',
          'at': 40,
          'pose': 'kneel',
          'wears': 'coat',
          'color': 'olive',
        },
        {
          'id': 'jane',
          'at': 62,
          'wears': 'dress',
          'color': 'rose',
          'hair': 'bun',
          'hairColor': 'gold',
          'facing': 'left',
        },
      ],
    },
    ['jane', 'bingley'],
  ),
  _m(
    58,
    'One long walk',
    'They both apologize. This time, nobody is insulted.',
    const {
      'place': 'field',
      'hour': 'dusk',
      'mood': 'warm',
      'people': [
        {..._lizzy, 'at': 46, 'pose': 'walk'},
        {..._darcy, 'at': 60, 'pose': 'walk'},
      ],
      'things': [
        {'kind': 'tree', 'at': 14},
      ],
    },
    ['elizabeth', 'darcy'],
  ),
];
