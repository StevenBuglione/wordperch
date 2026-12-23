import 'package:a2ui_flutter/a2ui_flutter.dart';

import '../cards/floor.dart';
import '../cards/grove.dart';
import '../cards/loom.dart';
import '../cards/untangle.dart';
import '../cards/world_paint.dart';
import 'catalog_world_mystery.dart';
import 'catalog_world_wide.dart';
import 'story_card.dart';

final worldCards = <ComponentImplementation>[
  ...mysteryCards,
  ...wideCards,
  storyCard(
    'StepRail',
    (p, _) => StepRail(
      labels: p.words('labels'),
      details: p.words('details'),
      index: p.whole('index'),
      move: (n) => p.write('index', n),
    ),
    values: ['labels', 'details', 'index'],
  ),
  storyCard(
    'Loom',
    (p, _) => Loom(
      people: p.rows('people'),
      moments: p.rows('moments'),
      at: p.whole('at'),
      only: p.words('only'),
      move: (n) => p.write('at', n),
    ),
    values: ['people', 'moments', 'at', 'only'],
  ),
  storyCard(
    'Untangle',
    (p, _) => Untangle(
      events: p.rows('events'),
      at: p.whole('at'),
      straight: p.boolean('straight') ?? false,
      move: (n) => p.write('at', n),
    ),
    values: ['events', 'at', 'straight'],
  ),
  storyCard(
    'Grove',
    (p, _) => Grove(
      people: p.rows('people'),
      ties: p.rows('ties'),
      steps: p.rows('steps'),
      step: p.whole('step'),
      focus: p.words('focus'),
      choose: (id) =>
          p.write('focus', p.words('focus').contains(id) ? <String>[] : [id]),
    ),
    values: ['people', 'ties', 'steps', 'step', 'focus'],
  ),
  storyCard(
    'FloorStage',
    (p, _) => FloorStage(
      rooms: p.rows('rooms'),
      doors: p.rows('doors'),
      people: p.rows('people'),
      beats: p.rows('beats'),
      beat: p.whole('beat'),
      move: (n) => p.write('beat', n),
    ),
    values: ['rooms', 'doors', 'people', 'beats', 'beat'],
  ),
];
