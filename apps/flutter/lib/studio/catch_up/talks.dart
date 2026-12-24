import '../../domain/catch_up.dart';
import '../../domain/stage_event.dart';
import '../chat_preview/stage/script.dart';

const _romantic = 'I am not romantic, you know. I never was.';
const _named =
    'This preservation of favourable variations and the rejection of injurious variations, I call Natural Selection.';

const spokenLines = {
  'novel': [BookLine(_romantic, 22)],
  'science': [BookLine(_named, 4)],
};

final _lengths = [
  for (final size
      in '5 4 10 6 5 13 11 11 10 13 9 4 9 7 10 19 7 29 11 9 11 10'.split(' '))
    int.parse(size),
];
const _charlotte = {
  3: [.83],
  5: [.26, .27, .45, .68, .72],
  6: [.1, .3, .35, .46, .5, .53, .56],
  9: [.55, .59, .63],
  13: [.03],
  18: [.07, .09, .12, .5, .91],
  20: [.55, .59, .62, .65, .82],
  21: [.05],
  22: [.01, .05, .14, .22, .33, .73, .78, .85, .91, .96],
};

Map<String, Object?> _charlotteAt([String open = '']) => {
  'deeds': const <Object?>[],
  'lit': 0,
  'chapters': [
    for (final (i, size) in _lengths.indexed)
      {'number': i + 1, 'title': 'Chapter ${i + 1}', 'size': size},
  ],
  'people': [
    {
      'id': 'charlotte',
      'name': 'Charlotte',
      'on': [
        for (final MapEntry(key: chapter, value: spots) in _charlotte.entries)
          for (final at in spots) {'chapter': chapter, 'at': at, 'much': .8},
      ],
    },
  ],
  'moments': const [
    {
      'id': 'romantic',
      'who': ['charlotte'],
      'chapter': 22,
      'at': .88,
      'quote': _romantic,
    },
  ],
  'open': open,
  'left': .44,
};

final talkMeBackIn = StageScript(
  title: 'Talk me back in',
  book: 'test',
  reached: const {'chapter': 23, 'progressPercent': 32},
  cues: {
    'charlotte': cue(
      'edge',
      'Edge',
      'Charlotte is named in 9 of the 22 chapters read so far.',
      _charlotteAt(),
    ),
    'romantic': cue(
      'edge',
      'Edge',
      'Chapter 22: $_romantic',
      _charlotteAt('romantic'),
      source: StageSource.quoted,
      chapter: 22,
      quote: _romantic,
    ),
  },
  beats: const [
    Beat(
      'You’re at Longbourn, with the Bennets. Charlotte has just agreed to marry Mr. Collins. He had asked Elizabeth first, and she turned him down, to her mother’s despair. Then Charlotte took him, only days later, and',
      think: 1300,
      cut: 'only days',
    ),
    Beat(
      '[[charlotte]]Elizabeth’s closest friend, and Sir William’s eldest daughter. [[romantic]]She says it herself: she isn’t romantic. All she wants is a comfortable home. [[wait 500]][[leave edge]]So, back at Longbourn. Elizabeth has heard the news, and her family hasn’t. The Bingleys have gone to London, and Jane is afraid they won’t be back. You stopped just as Sir William walked in. Ready to go on?',
      asked: 'Wait, who’s Charlotte?',
      think: 800,
    ),
    Beat('', asked: 'Yes, go on.', readsOn: true, think: 350),
  ],
);

final whatDoYouRemember = StageScript(
  title: 'What do you remember?',
  book: 'test',
  reached: const {'chapter': 4, 'progressPercent': 17},
  cues: {
    for (final lifted in [false, true])
      lifted ? 'lift' : 'page': cue(
        'line',
        'Passage',
        'Chapter 4: $_named',
        {
          'heading': 'Natural Selection',
          'text': _named,
          'quote': _named,
          'lifted': lifted,
          'lit': '',
        },
        source: StageSource.quoted,
        chapter: 4,
        quote: _named,
      ),
  },
  beats: const [
    Beat('What do you remember?', think: 1300),
    Beat(
      'Yes, far more are born than can live. That’s the heart of it. But strength is only part of it. [[page]]Any small difference that helps tends to be kept, and passed on. [[lift]]He calls that natural selection. [[wait 900]][[leave line]]You stopped where he says it is at work every day and every hour, all over the world. Ready to go on?',
      asked: 'Um, more animals are born than can live. So the strongest win?',
    ),
    Beat('', asked: 'Yes, read to me.', readsOn: true, think: 350),
  ],
);
