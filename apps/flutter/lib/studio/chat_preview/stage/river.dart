import '../../../domain/stage_event.dart';
import '../../sample_chapter.dart';
import 'script.dart';

const _opening =
    'Mara traced the tide lines on the map, counting the hours as her mother had taught her.';

final _page = sampleChapter(
  'The crossing',
  _opening,
).split('\n\n').skip(1).take(6).join('\n\n').trim();

final _spot = () {
  final start = sampleChapter('The crossing', _opening).indexOf(riverLine);
  return (href: 'a', start: start, end: start + riverLine.length);
}();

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
  place: _spot,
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
      [-6, 44],
      [18, 52],
      [40, 62],
      [62, 66],
      [84, 76],
      [108, 90],
    ],
    'width': 20,
  },
];

const _spots = [
  {'id': 'house', 'name': 'Lamp house', 'x': 72, 'y': 32},
  {'id': 'landing', 'name': 'Ferry steps', 'x': 32, 'y': 87},
  {'id': 'path', 'name': 'Old path', 'x': 20, 'y': 112},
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
        [20, 112],
        [24, 99],
        [32, 87],
      ],
      'state': 'there',
    },
    {
      'id': 'bridge',
      'path': [
        [32, 87],
        [53, 60],
        [72, 32],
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
}) => cue(
  'place',
  'Place',
  plain,
  data,
  source: source,
  chapter: source == StageSource.reading ? 1 : null,
  quote: source == StageSource.reading ? riverLine : null,
  place: source == StageSource.reading ? _spot : null,
  from: from,
);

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
    'light': _chart(
      'The lamp house is across the water from Mara.',
      _place('gone', rise: 1, focus: 'house', mara: true),
    ),
    'lamp': _chart(
      'The lamp house is on the far bank. A light moves between its windows, then goes out.',
      _place('gone', rise: 1, mara: true),
    ),
    'imagined': _chart(
      'What if the bridge still stood: a short walk from the ferry steps to the lamp house.',
      _place('imagined', mara: true),
      source: StageSource.whatIf,
    ),
  },
  beats: const [
    Beat(
      '[[page]]It changes in one line. [[lift]]The river is wider, and the bridge has gone. Let me draw it for you.',
      reads: [1, 1, 1],
      then:
          '[[before]]This is what her map says. You could walk from the ferry steps to the lamp house. [[wait 350]][[after]]And this is what she finds. [[wait 500]][[mara]]So Mara stands here with a map that’s wrong, [[light]]and the only light is on the other side.',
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

final slowScript = StageScript(
  title: 'A picture that’s late',
  book: 'test',
  turns: true,
  cues: crossingScript.cues,
  beats: const [
    Beat(
      '[[expect]]Mara has a map her mother drew, and it shows a bridge right by the ferry steps. She has walked it in her head for years. [[late 2600 before]]There. That’s the river as the map has it.',
      asked: 'Where’s the bridge meant to be?',
      free: false,
      think: 700,
    ),
    Beat(
      '[[fail after]]Now it’s gone, and the water is wider than she remembers. She’s on this bank, at the steps, and the lamp house is on the other one.',
      asked: 'And now?',
      free: false,
      think: 700,
    ),
    Beat(
      '[[light]]Across the water from her. That’s the lamp house, on the far bank, and it’s the only light she can see from the steps. She has no boat, and the ferry doesn’t run at night.',
      asked: 'Where’s the light?',
      free: false,
      think: 700,
    ),
  ],
);
