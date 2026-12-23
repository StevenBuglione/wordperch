import 'package:a2ui_flutter/a2ui_flutter.dart';

import '../cards/asks.dart';
import '../cards/ink.dart';
import '../cards/lock_screen.dart';
import '../cards/model_lab.dart';
import '../cards/models.dart';
import '../cards/moods.dart';
import '../cards/night_sky.dart';
import '../cards/paper_lens.dart';
import '../cards/step_bar.dart';
import '../cards/theory.dart';
import '../cards/thresholds.dart';
import '../cards/tracker.dart';
import '../cards/tv_room.dart';
import '../scene/scene_board.dart';
import 'story_card.dart';

final touchCards = <ComponentImplementation>[
  storyCard(
    'SceneBoard',
    (p, _) => SceneBoard(scenes: p.rows('scenes')),
    values: ['scenes'],
  ),
  storyCard(
    'TvRoom',
    (p, _) => TvRoom(
      title: p.string('title') ?? '',
      chapters: p.rows('chapters'),
      lights: p.rows('lights'),
      threads: p.rows('threads'),
      place: p.whole('place', 1),
      chapter: p.whole('chapter'),
      goTo: (n) => p.write('chapter', n),
    ),
    values: ['title', 'chapters', 'lights', 'threads', 'place', 'chapter'],
  ),
  storyCard(
    'StepBar',
    (p, _) => StepBar(
      text: p.string('text') ?? '',
      label: p.string('label') ?? '',
      next: () => p.send('onNext'),
    ),
    values: ['text', 'label'],
    actions: ['onNext'],
  ),
  storyCard(
    'Tracker',
    (p, _) => Tracker(
      name: p.string('name') ?? '',
      unit: p.string('unit') ?? '',
      hits: p.rows('hits'),
      total: p.whole('total', 1),
      place: p.whole('place', 1),
      scanned: p.number('scanned') ?? 0,
      picked: p.whole('picked', -1),
      pick: (i) => p.write('picked', i),
    ),
    values: ['name', 'unit', 'hits', 'total', 'place', 'scanned', 'picked'],
  ),
  storyCard(
    'NightDial',
    (p, _) => NightDial(
      minutes: p.whole('minutes', 25),
      change: (n) => p.write('minutes', n),
    ),
    values: ['minutes'],
  ),
  storyCard(
    'ScenePick',
    (p, _) => ScenePick(
      options: p.rows('options'),
      picked: p.whole('picked', -1),
      pick: (i) {
        p.write('picked', i);
        p.send('onPick');
      },
    ),
    values: ['options', 'picked'],
    actions: ['onPick'],
  ),
  storyCard(
    'ModelLab',
    (p, _) => ModelLab(
      model: switch (p.value('model')) {
        final Fields f => f,
        _ => const {},
      },
      dials: [
        for (final n in p.list('dials'))
          if (n is num) n.toDouble(),
      ],
      guess: p.number('guess') ?? .5,
      setDials: (v) => p.write('dials', v),
      setGuess: (v) => p.write('guess', v),
      finished: () => p.send('onFinish'),
    ),
    values: ['model', 'dials', 'guess'],
    actions: ['onFinish'],
  ),
  storyCard(
    'TheoryBoard',
    (p, _) => TheoryBoard(
      theory: p.string('theory') ?? '',
      clues: p.rows('clues'),
      pinned: p.words('pinned'),
      sure: p.number('sure') ?? .4,
      settled: p.boolean('settled') ?? false,
      verdict: p.string('verdict') ?? '',
      from: p.string('from') ?? 'Your theory',
      next: p.string('next') ?? 'Read on',
      pin: (ids) => p.write('pinned', ids),
      feel: (v) => p.write('sure', v),
      read: () {
        p.write('settled', true);
        p.send('onSettle');
      },
    ),
    values: [
      'theory',
      'clues',
      'pinned',
      'sure',
      'settled',
      'verdict',
      'from',
      'next',
    ],
    actions: ['onSettle'],
  ),
  storyCard(
    'MoodPages',
    (p, _) => MoodPages(
      passages: p.rows('passages'),
      on: p.boolean('on') ?? false,
      toggle: (on) => p.write('on', on),
    ),
    values: ['passages', 'on'],
  ),
  storyCard(
    'WelcomeBack',
    (p, _) {
      final gaps = p.rows('gaps');
      final gap = p.whole('gap');
      return WelcomeBack(
        gaps: gaps,
        gap: gap,
        choose: (i) => p.write('gap', i),
        go: () {
          p.write('next', gaps[gap].text('next', 'lift'));
          p.send('onGo');
        },
      );
    },
    values: ['gaps', 'gap', 'next'],
    actions: ['onGo'],
  ),
  storyCard(
    'NightClose',
    (p, _) => NightClose(
      cover: p.string('cover') ?? '',
      lines: p.words('lines'),
      kept: p.whole('kept', -1),
      tomorrow: p.string('tomorrow') ?? '',
      keep: (i) {
        p.write('kept', i);
        p.send('onKeep');
      },
    ),
    values: ['cover', 'lines', 'kept', 'tomorrow'],
    actions: ['onKeep'],
  ),
  storyCard(
    'CoverDoor',
    (p, _) => CoverDoor(
      cover: p.string('cover') ?? '',
      title: p.string('title') ?? '',
      detail: p.string('detail') ?? '',
      open: () => p.send('onOpen'),
    ),
    values: ['cover', 'title', 'detail'],
    actions: ['onOpen'],
  ),
  storyCard(
    'InkPage',
    (p, _) => InkPage(
      text: p.string('text') ?? '',
      said: p.string('said') ?? '',
      circle: (words) {
        p.write('circled', words);
        p.send('onCircle');
      },
    ),
    values: ['text', 'said', 'circled'],
    actions: ['onCircle'],
  ),
  storyCard(
    'SketchPad',
    (p, _) => SketchPad(names: p.words('names')),
    values: ['names'],
  ),
  storyCard(
    'PaperLens',
    (p, _) => PaperLens(
      text: p.string('text') ?? '',
      book: p.string('book') ?? '',
      place: p.string('place') ?? '',
      marks: p.rows('marks'),
      found: p.boolean('found') ?? false,
      picked: p.whole('picked', -1),
      scan: () {
        p.write('found', true);
        p.send('onScan');
      },
      pick: (i) => p.write('picked', i),
    ),
    values: ['text', 'book', 'place', 'marks', 'found', 'picked'],
    actions: ['onScan'],
  ),
  storyCard(
    'LockScreen',
    (p, _) => LockScreen(
      scene: p.value('scene'),
      time: p.string('time') ?? '',
      day: p.string('day') ?? '',
      cover: p.string('cover') ?? '',
      title: p.string('title') ?? '',
      left: p.string('left') ?? '',
      progress: p.number('progress') ?? 0,
      playing: p.boolean('playing') ?? false,
      question: p.string('question') ?? '',
      choices: p.rows('choices'),
      picked: p.whole('picked', -1),
      reply: p.string('reply') ?? '',
      toggle: (on) => p.write('playing', on),
      pick: (i) => p.write('picked', i),
      open: () => p.send('onOpen'),
    ),
    values: [
      'scene',
      'time',
      'day',
      'cover',
      'title',
      'left',
      'progress',
      'playing',
      'question',
      'choices',
      'picked',
      'reply',
    ],
    actions: ['onOpen'],
  ),
  storyCard(
    'NightSky',
    (p, _) => NightSky(
      today:
          DateTime.tryParse(p.string('today') ?? '') ?? DateTime(2026, 12, 22),
      ahead: p.whole('ahead'),
      note: p.string('note') ?? '',
      move: (n) => p.write('ahead', n),
    ),
    values: ['today', 'ahead', 'note'],
  ),
];
