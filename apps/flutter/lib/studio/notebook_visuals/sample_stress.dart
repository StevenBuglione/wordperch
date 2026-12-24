import 'package:material_ui/material_ui.dart';

import '../../domain/notebook_visuals/book_map.dart';
import '../../domain/notebook_visuals/finished_book.dart';
import '../../domain/notebook_visuals/note_sheet.dart';
import '../../domain/notebook_visuals/note_source.dart';
import '../../domain/notebook_visuals/tidying.dart';
import 'sample.dart';

const _names = [
  'Admiral Constantine Fairweather-Okonkwo',
  'Nell',
  'The Countess of Lower Marrowby',
  'Pip Underhill',
  'Dr. Anneliese Schwarzenberger',
  'Old Tam',
  'The harbour at Saint Eulalia-by-the-Sea',
  'Josephine Bell',
  'Marrowby Hall',
  'The Unsinkable',
  'Captain Reyes',
  'Bartholomew',
  'The missing logbook',
  'Sister Agnes',
  'Wren',
  'The lighthouse',
  'Lord Marrowby',
  'Hugo Lindqvist-Montgomery',
  'The brass compass',
  'Ivy',
  'The customs house',
  'Mr. Pettibone',
  'Salt Lane',
  'Ottoline',
];
const _pairs = [
  (0, 1, 'raised her'),
  (1, 3, 'trusts'),
  (0, 9, 'commands'),
  (2, 16, 'married'),
  (2, 8, 'owns'),
  (4, 0, 'is secretly blackmailing'),
  (5, 15, 'keeps'),
  (6, 9, 'waits for'),
  (7, 1, 'envies'),
  (10, 9, 'sank'),
  (10, 12, 'burned'),
  (11, 2, 'serves'),
  (12, 4, 'found by'),
  (13, 14, 'took in'),
  (14, 1, 'sister of'),
  (16, 17, 'owes'),
  (17, 20, 'runs'),
  (18, 1, 'given to'),
  (19, 3, 'loves'),
  (20, 6, 'overlooks'),
  (21, 20, 'works at'),
  (22, 6, 'leads to'),
  (23, 2, 'daughter of'),
  (23, 10, 'runs away with'),
  (1, 10, 'accuses'),
  (1, 15, 'hides in'),
  (0, 16, 'despises'),
];

const _source = NoteSource('x', NoteOrigin.wrote, chapter: 3);

final stressSample = NotebookSample(
  title: 'The Unsinkable Admiral Fairweather and Other Regrettable Voyages',
  place: 'Chapters 30 to 48',
  primary: const HSLColor.fromAHSL(1, 2, .7, .5),
  accent: const HSLColor.fromAHSL(1, 58, .06, .5),
  finished: FinishedBook(
    notes: 1204,
    made: const [
      Statement(
        'Everyone aboard is running from the same night, and only Nell was '
        'too young to know it.',
        sources: [_source],
      ),
    ],
    map: BookMap(
      [
        for (final (i, name) in _names.indexed)
          MapThing(
            id: 't$i',
            name: name,
            kind: switch (i) {
              6 || 8 || 15 || 20 || 22 => ThingKind.place,
              9 || 12 || 18 => ThingKind.thing,
              _ => ThingKind.person,
            },
            moments: [
              ThingMoment(1 + i, 'What you wrote about $name when you met.'),
              ThingMoment(
                25 + i,
                'How you saw it much later on.',
                sources: const [_source],
              ),
            ],
          ),
      ],
      [
        for (final (i, (from, to, words)) in _pairs.indexed)
          MapTie('t$from', 't$to', [TieMoment(2 + i, words)]),
      ],
    ),
    wondered: const [
      Wondered(
        'q',
        Statement(
          'If the logbook was burned in chapter eleven, how can the doctor '
          'quote from it at dinner nineteen chapters later?',
          sources: [_source],
        ),
      ),
    ],
  ),
  scraps: const [
    Scrap(
      '1',
      'It is a truth the sea has never troubled to conceal that an admiral '
          'without a ship is merely a man in an expensive hat, shouting.',
      _source,
    ),
  ],
  tidied: const [
    TidiedNote(
      id: 'n1',
      kind: TidiedKind.person,
      title: 'An admiral without a ship is a man in an expensive hat',
      from: {'1'},
      about: 'Admiral Constantine Fairweather-Okonkwo',
      linkedTo: 'Hats, uniforms and other ways of being somebody',
    ),
  ],
  spoken: const [
    (
      said:
          'I keep thinking the admiral isn’t brave at all he just can’t '
          'stand anyone seeing him afraid and that’s why he never sleeps '
          'below deck',
      note:
          'The admiral isn’t brave. He can’t stand anyone seeing him '
          'afraid, and that’s why he never sleeps below deck.',
    ),
  ],
  sheet: const SheetNote(
    id: 's',
    title: 'Why the admiral never sleeps below deck',
    short: 'fear, dressed up as duty, for forty-eight chapters.',
    points: [
      SheetPoint(
        'p1',
        'He tells Nell it’s for the stars. He tells the doctor it’s for the '
            'air. He tells the crew nothing, and they notice.',
        question: 'What reason does he give, and to whom?',
        heading: 'Three excuses',
      ),
      SheetPoint(
        'p2',
        'The night the first ship went down he was below.',
        question: 'What happened below deck?',
      ),
      SheetPoint('p3', 'Wren worked it out first.', heading: 'Seen anyway'),
    ],
  ),
  rules: const [
    NoteRule(
      'r1',
      'Whenever somebody lies to Nell, write down who, where they were and '
          'what they stood to lose',
    ),
  ],
  suggestion: 'Skip the recipes',
);
