import '../../../domain/stage_event.dart';
import 'script.dart';

const _line =
    'There is no better, there is no more open door by which you can enter into the study of natural philosophy, than by considering the physical phenomena of a candle.';

const _nodes = [
  {'id': 'heat', 'name': 'Heat'},
  {'id': 'wax', 'name': 'Liquid wax'},
  {'id': 'gas', 'name': 'Gas'},
  {'id': 'flame', 'name': 'Flame'},
];

const _links = [
  {'from': 'heat', 'to': 'wax', 'label': 'melts the top into', 'kind': 'cause'},
  {
    'from': 'wax',
    'to': 'gas',
    'label': 'climbs the wick and becomes',
    'kind': 'cause',
  },
  {'from': 'gas', 'to': 'flame', 'label': 'burns as', 'kind': 'cause'},
  {'from': 'flame', 'to': 'heat', 'label': 'gives off', 'kind': 'cause'},
];

Cue _round(
  String plain, {
  int shown = 4,
  List<String> blanks = const [],
  List<String> lit = const [],
  Map<String, Object?>? ask,
}) => cue('round', 'Ties', plain, {
  'nodes': _nodes.take(shown).toList(),
  'links': _links,
  'focus': '',
  'shape': 'ring',
  'blanks': blanks,
  'lit': lit,
  'ask': ?ask,
}, source: StageSource.reading);

Cue _passage({required bool lifted}) => cue(
  'door',
  'Passage',
  'Chapter 1: $_line',
  {'heading': '', 'text': _line, 'quote': _line, 'lifted': lifted, 'lit': ''},
  source: StageSource.quoted,
  chapter: 1,
  quote: _line,
);

final candleScript = StageScript(
  title: 'How a candle keeps going',
  book: 'candle',
  cues: {
    'door': _passage(lifted: true),
    'melt': _round(
      'Heat melts the top of the candle into liquid wax.',
      shown: 2,
    ),
    'climb': _round(
      'The liquid wax climbs the wick and becomes something else. What?',
      shown: 3,
      blanks: ['gas'],
      ask: const {
        'text': 'What does it turn into?',
        'choices': [
          {'id': 'smoke', 'text': 'Smoke'},
          {'id': 'gas', 'text': 'Gas'},
          {'id': 'ash', 'text': 'Ash'},
        ],
      },
    ),
    'gas': _round('The wax becomes a gas.', shown: 3),
    'whole': _round(
      'Heat melts the wax, the wax climbs and becomes a gas, the gas burns as a flame, and the flame makes more heat.',
    ),
    'yours': _round(
      'The same loop with two names hidden, for you to say.',
      blanks: ['gas', 'flame'],
    ),
    'half': _round('You have the gas. One name is left.', blanks: ['flame']),
  },
  beats: const [
    Beat(
      '[[door]]There is no more open door, he says. Into the whole study of natural philosophy, by way of a candle. So let’s take him at his word.',
      reads: [1, 2],
      then:
          '[[melt]]It starts with heat. That melts a little pool of wax at the top. [[climb]]The wax climbs the wick, and near the flame it changes. Into what, do you think?',
      asked: 'How does a candle keep itself going?',
      think: 600,
    ),
    Beat(
      '[[gas]]It’s a gas. The wick hardly burns at all. [[wait 300]][[whole]]It’s the gas that burns. And the flame makes the heat that melts more wax. So it goes round, for as long as there’s wax. [[wait 700]][[yours]]Now you tell it to me. What happens after the wax climbs?',
      touch: 'answer:gas',
      think: 400,
    ),
    Beat(
      '[[half]]Good, that’s the step most people miss. [[wait 300]]And the gas does what?',
      asked: 'It turns into a gas.',
      think: 500,
    ),
    Beat(
      '[[whole]]That’s all of it. So when you blow a candle out, you’re really blowing the gas away.',
      asked: 'It burns, and that’s the flame.',
      think: 500,
    ),
  ],
);

const plainScript = StageScript(
  title: 'A plain question',
  book: 'v2',
  cues: {},
  beats: [
    Beat(
      'It means joining a cutting from one tree onto the roots of another, so the two grow as one. It’s how you keep a good apple going, because a seed never comes out the same.',
      asked: 'What does grafting mean?',
      think: 700,
    ),
    Beat(
      'No. The join heals over in a season or so, but you can usually see it, as a bump low on the trunk.',
      asked: 'Does it hurt the tree?',
      think: 700,
    ),
  ],
);
