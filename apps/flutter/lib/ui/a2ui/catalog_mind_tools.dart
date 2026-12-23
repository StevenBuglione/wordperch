import 'package:a2ui_flutter/a2ui_flutter.dart';

import '../cards/book_path.dart';
import '../cards/cook.dart';
import '../cards/day_route.dart';
import '../cards/equation.dart';
import '../cards/models.dart';
import '../cards/step_code.dart';
import 'story_card.dart';

final toolCards = <ComponentImplementation>[
  storyCard(
    'CookAlong',
    (p, _) => CookAlong(
      steps: p.rows('steps'),
      at: p.whole('at'),
      serves: p.whole('serves', 2),
      base: p.whole('base', 2).clamp(1, 100),
      ingredients: p.rows('ingredients'),
      move: (n) => p.write('at', n),
    ),
    values: ['steps', 'at', 'serves', 'base', 'ingredients'],
  ),
  storyCard(
    'DayRoute',
    (p, _) => DayRoute(
      stops: p.rows('stops'),
      terrain: p.rows('terrain'),
      ground: p.string('ground') ?? 'land',
      day: p.number('day') ?? 0,
      wet: p.boolean('wet') ?? false,
      move: (v) => p.write('day', v),
    ),
    values: ['stops', 'terrain', 'ground', 'day', 'wet'],
  ),
  storyCard(
    'EquationCard',
    (p, _) {
      final values = switch (p.value('values')) {
        final Fields f => f,
        _ => const <Object?, Object?>{},
      };
      return EquationCard(
        formula: p.string('formula') ?? '',
        terms: p.rows('terms'),
        result: p.rows('result').firstOrNull ?? const {},
        pictures: p.rows('pictures'),
        says: p.rows('says'),
        source: p.string('source') ?? '',
        values: values,
        move: (id, v) => p.write('values', {...values, id: v}),
      );
    },
    values: [
      'formula',
      'terms',
      'result',
      'pictures',
      'says',
      'source',
      'values',
    ],
  ),
  storyCard(
    'StepCode',
    (p, _) => StepCode(
      lines: p.rows('lines'),
      values: p.rows('values'),
      frames: p.rows('frames'),
    ),
    values: ['lines', 'values', 'frames'],
  ),
  storyCard(
    'BookPath',
    (p, _) => BookPath(
      weeks: p.rows('weeks'),
      at: p.whole('at'),
      pick: (n) => p.write('at', n),
    ),
    values: ['weeks', 'at'],
  ),
];
