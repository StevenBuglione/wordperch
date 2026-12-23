import 'package:a2ui_flutter/a2ui_flutter.dart';

import '../cards/arch.dart';
import '../cards/daily.dart';
import '../cards/memory_house.dart';
import '../cards/models.dart';
import '../cards/rebuild_web.dart';
import '../cards/smaller.dart';
import '../cards/sure.dart';
import '../cards/teach.dart';
import '../cards/tongues.dart';
import '../cards/week.dart';
import 'story_card.dart';

final learnCards = <ComponentImplementation>[
  storyCard(
    'ArgumentHall',
    (p, _) => ArgumentHall(
      claim: p.string('claim') ?? '',
      reasons: p.rows('reasons'),
      ground: p.rows('ground').firstOrNull ?? const {},
      pulled: p.whole('pulled', -1),
      pull: (i) {
        p.write('pulled', i);
        p.send('onPull');
      },
    ),
    values: ['claim', 'reasons', 'ground', 'pulled'],
    actions: ['onPull'],
  ),
  storyCard(
    'TeachBack',
    (p, _) => TeachBack(
      ideas: p.rows('ideas'),
      said: p.string('said') ?? '',
      asked: p.string('asked') ?? '',
      mood: p.string('mood') ?? '',
      open: (i) {
        p.write('opened', i);
        p.send('onOpen');
      },
    ),
    values: ['ideas', 'said', 'asked', 'mood', 'opened'],
    actions: ['onOpen'],
  ),
  storyCard(
    'DailyMix',
    (p, _) =>
        DailyMix(moments: p.rows('moments'), done: () => p.send('onDone')),
    values: ['moments'],
    actions: ['onDone'],
  ),
  storyCard(
    'SureDial',
    (p, _) =>
        SureDial(claims: p.rows('claims'), verdict: p.string('verdict') ?? ''),
    values: ['claims', 'verdict'],
  ),
  storyCard(
    'WeekTrial',
    (p, _) => WeekTrial(
      advice: p.string('advice') ?? '',
      source: p.string('source') ?? '',
      days: p.rows('days'),
      found: p.string('found') ?? '',
      fill: (day, level) {
        p.write('last', {'day': day, 'level': level});
        p.send('onFill');
      },
    ),
    values: ['advice', 'source', 'days', 'found', 'last'],
    actions: ['onFill'],
  ),
  storyCard(
    'TwoTongues',
    (p, _) => TwoTongues(
      lines: p.rows('lines'),
      scene: p.value('scene'),
      level: p.number('level') ?? 0,
      from: p.string('from') ?? '',
      to: p.string('to') ?? '',
      done: p.string('done') ?? '',
      move: (v) => p.write('level', v),
    ),
    values: ['lines', 'scene', 'level', 'from', 'to', 'done'],
  ),
  storyCard(
    'RebuildWeb',
    (p, _) => RebuildWeb(
      people: [for (final f in p.rows('people')) Person(f)],
      bonds: [for (final f in p.rows('bonds')) Bond(f)],
      shown: p.boolean('shown') ?? false,
      reveal: (on) {
        p.write('shown', on);
        p.send('onReveal');
      },
    ),
    values: ['people', 'bonds', 'shown'],
    actions: ['onReveal'],
  ),
  storyCard(
    'MemoryHouse',
    (p, _) => MemoryHouse(
      rooms: p.rows('rooms'),
      at: p.whole('at', -1),
      hidden: p.boolean('hidden') ?? false,
      move: (n) => p.write('at', n),
    ),
    values: ['rooms', 'at', 'hidden'],
  ),
  storyCard(
    'SayItSmaller',
    (p, _) => SayItSmaller(
      words: p.rows('words'),
      goals: p.rows('goals'),
      lost: p.rows('lost'),
    ),
    values: ['words', 'goals', 'lost'],
  ),
];
