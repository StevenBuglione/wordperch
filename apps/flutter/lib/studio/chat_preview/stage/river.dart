import '../../../domain/stage_event.dart';
import '../../sample_chapter.dart';
import 'script.dart';

final _page = sampleChapter(
  'The crossing',
  'Mara traced the tide lines on the map, counting the hours as her mother had taught her.',
).split('\n\n').skip(1).take(6).join('\n\n').trim();

const _bell =
    'Far off, in the direction of the missing bridge, a bell rang once.';

Map<String, Object?> _passage({
  bool lifted = false,
  String lit = '',
  String? echo,
}) => {
  'heading': 'The crossing',
  'text': _page,
  'quote': riverLine,
  'lifted': lifted,
  'lit': lit,
  'echo': ?echo,
  if (echo != null) 'echoFrom': 'Later, as the key turns',
};

Cue _line(String plain, Map<String, Object?> data) => cue(
  'line',
  'Passage',
  plain,
  data,
  source: StageSource.quoted,
  chapter: 1,
  quote: riverLine,
);

final lineScript = StageScript(
  title: 'Why that line?',
  book: 'test',
  cues: {
    'page': _line('Chapter 1: $riverLine', _passage()),
    'lift': _line('Chapter 1: $riverLine', _passage(lifted: true)),
    'only': _line(
      'The word that matters is “only”.',
      _passage(lifted: true, lit: 'Only'),
    ),
    'gone': _line(
      'The words that matter are “the little bridge had gone”.',
      _passage(lifted: true, lit: 'the little bridge had gone'),
    ),
    'echo': _line(
      'Two lines: $riverLine And later: $_bell',
      _passage(lifted: true, lit: 'the little bridge had gone', echo: _bell),
    ),
  },
  beats: const [
    Beat(
      '[[page]]It goes by so quickly you could miss it. [[lift]]Only the river had changed. It was wider now, and the little bridge had gone. [[only]]Look at how it starts. Only. As if a river moving were nothing. [[gone]]And then the bridge, right at the end, almost as an afterthought.',
      asked: 'Why does everyone make a fuss about the bridge?',
      think: 600,
    ),
    Beat(
      '[[echo]]Once, at the end of the chapter. A bell rings from where the bridge used to be. So either something is still there, or someone is.',
      asked: 'Does it ever come back?',
      think: 800,
      free: false,
    ),
  ],
);

const _water = [
  {
    'path': [
      [-12, 30],
      [14, 41],
      [36, 58],
      [58, 66],
      [82, 82],
      [112, 92],
    ],
    'width': 25,
  },
];

const _spots = [
  {'id': 'house', 'name': 'Lamp house', 'x': 70, 'y': 38},
  {'id': 'landing', 'name': 'Ferry steps', 'x': 33, 'y': 84},
  {'id': 'path', 'name': 'Old path', 'x': 16, 'y': 108},
];

Map<String, Object?> _place(
  String bridge, {
  double rise = 0,
  String focus = '',
  bool mara = false,
}) => {
  'line': riverLine,
  'waters': _water,
  'ways': [
    {
      'id': 'walk',
      'path': [
        [16, 108],
        [23, 97],
        [33, 84],
      ],
      'state': 'there',
    },
    {
      'id': 'bridge',
      'path': [
        [33, 84],
        [51, 61],
        [70, 38],
      ],
      'state': bridge,
    },
  ],
  'places': _spots,
  'people': [
    if (mara) {'id': 'mara', 'name': 'Mara', 'at': 'landing'},
  ],
  'rise': rise,
  'focus': focus,
};

Cue _chart(
  String plain,
  Map<String, Object?> data, {
  StageSource source = StageSource.reading,
  String? from,
}) => cue('place', 'Place', plain, data, source: source, from: from);

final crossingScript = StageScript(
  title: 'The crossing',
  book: 'test',
  cues: {
    ...lineScript.cues,
    'before': _chart(
      'The river as Mara’s map has it: a bridge from the ferry steps to the lamp house.',
      _place('there'),
      from: 'quote',
    ),
    'after': _chart(
      'The river now: wider, with no bridge between the ferry steps and the lamp house.',
      _place('gone', rise: 1),
    ),
    'mara': _chart(
      'Mara is at the ferry steps, with the river between her and the lamp house.',
      _place('gone', rise: 1, focus: 'landing', mara: true),
    ),
    'lamp': _chart(
      'The lamp house is on the far bank. A light moves between its windows, then goes out.',
      _place('gone', rise: 1, focus: 'house', mara: true),
    ),
    'imagined': _chart(
      'What if the bridge still stood: a short walk from the ferry steps to the lamp house.',
      _place('imagined', focus: 'house', mara: true),
      source: StageSource.whatIf,
    ),
  },
  beats: const [
    Beat(
      '[[page]]It changes in one line. [[lift]]The river is wider, and the bridge has gone. Let me draw it for you.',
      reads: [1, 1, 1],
      then: '[[before]]This is what her map says. You could walk from the ferry steps to the lamp house. [[wait 350]][[after]]And this is what she finds. [[wait 500]][[mara]]So Mara stands here with a map that’s wrong, and the only light is on the other side.',
      asked: 'I can’t picture where everything is.',
      think: 600,
    ),
    Beat(
      '[[lamp]]That’s the house with the lamp in it. She sees it move from window to window. Then, just as she takes out the key, it goes dark.',
      touch: 'house',
      think: 350,
    ),
    Beat(
      '[[imagined]]Then there’s no ferry, no waiting for the tide, and no door under the steps. She’d have walked straight past all of it.',
      asked: 'What if the bridge were still there?',
      think: 1500,
    ),
  ],
);
