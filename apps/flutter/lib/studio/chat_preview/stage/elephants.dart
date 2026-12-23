import '../../../domain/stage_event.dart';
import 'script.dart';

const _line =
    'The elephant is reckoned the slowest breeder of all known animals';
const _text =
    '$_line, and I have taken some pains to estimate its probable minimum rate of natural increase.';

Map<String, Object?> _count(
  double time, {
  double young = 6,
  bool hidden = false,
  double kept = 1,
  Map<String, Object?>? ask,
}) => {
  'line': '$_line.',
  'one': 'elephant',
  'many': 'elephants',
  'start': 2,
  'every': 51.3,
  'unit': 'years',
  'end': 750,
  'time': time,
  'kept': kept,
  'hidden': hidden,
  'control': {
    'id': 'young',
    'label': 'Young for each pair',
    'value': young,
    'min': 1,
    'max': 8,
    'step': 1,
    'per': 2,
  },
  'ask': ?ask,
};

Cue _herd(String plain, Map<String, Object?> data, {String? from}) => cue(
  'herd',
  'Count',
  plain,
  data,
  source: StageSource.reading,
  chapter: 3,
  from: from,
);

Cue _passage({required bool lifted}) => cue(
  'line',
  'Passage',
  'Chapter 3: $_line.',
  {
    'heading': 'Struggle for Existence',
    'text': _text,
    'quote': _line,
    'lifted': lifted,
    'lit': '',
  },
  source: StageSource.quoted,
  chapter: 3,
  quote: _line,
);

final elephantScript = StageScript(
  title: 'Too many elephants',
  book: 'origin',
  cues: {
    'page': _passage(lifted: false),
    'lift': _passage(lifted: true),
    'pair': _herd('Two elephants.', _count(0), from: 'quote'),
    'young': _herd(
      'Six elephants after 51 years, and a question: how many after 750?',
      _count(
        51.3,
        ask: const {
          'text': 'How many after 750 years?',
          'choices': [
            {'id': 'hundreds', 'text': 'Hundreds'},
            {'id': 'thousands', 'text': 'Thousands'},
            {'id': 'millions', 'text': 'Millions'},
          ],
        },
      ),
    ),
    'grown': _herd(
      'With six young for each pair, two elephants become about 19 million in 750 years.',
      _count(750),
    ),
    'level': _herd(
      'With two young for each pair, two elephants are still two after 750 years.',
      _count(750, young: 2),
    ),
    'kept': _herd(
      'For the number to hold still, all but two of 19 million never grow up.',
      _count(750, kept: 1.05e-7),
    ),
  },
  beats: const [
    Beat(
      '[[page]]He picks the hardest case he can find. [[lift]]The slowest breeder of all. If even elephants get out of hand, everything does. Let me set that up.',
      reads: [3, 3],
      then:
          '[[pair]]Start with two. [[young]]Say each pair has six young in a lifetime. That’s how it looks after fifty years. Now run it on to seven hundred and fifty. Have a guess.',
      asked: 'Why is he going on about elephants?',
      think: 600,
    ),
    Beat(
      '[[grown]]Watch. It looks like nothing for a century or two. Then it doesn’t. About nineteen million, from one pair. [[wait 500]]Now you try. How few young would keep the number still?',
      touch: 'answer:thousands',
      think: 400,
    ),
    Beat(
      '[[level]]Two. Exactly two, one to replace each parent. But they have six. [[wait 500]][[kept]]So nearly all the rest never get to grow up. That gap is the whole argument of the chapter.',
      touch: 'young=2',
      think: 400,
    ),
  ],
);
