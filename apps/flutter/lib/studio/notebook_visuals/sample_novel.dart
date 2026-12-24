import 'package:material_ui/material_ui.dart';

import '../../domain/notebook_visuals/book_map.dart';
import '../../domain/notebook_visuals/finished_book.dart';
import '../../domain/notebook_visuals/note_sheet.dart';
import '../../domain/notebook_visuals/note_source.dart';
import '../../domain/notebook_visuals/tidying.dart';
import 'sample.dart';

NoteSource _wrote(int n) => NoteSource('w$n', NoteOrigin.wrote, chapter: n);
NoteSource _said(int n) => NoteSource('s$n', NoteOrigin.said, chapter: n);
NoteSource _asked(int n) => NoteSource('a$n', NoteOrigin.asked, chapter: n);
NoteSource _line(int n) =>
    NoteSource('h$n', NoteOrigin.highlighted, chapter: n);
NoteSource _book(int n) => NoteSource('b$n', NoteOrigin.book, chapter: n);

MapThing _thing(
  String id,
  String name,
  ThingKind kind,
  List<(int, String)> moments, {
  int? gone,
}) => MapThing(
  id: id,
  name: name,
  kind: kind,
  moments: [
    for (final (chapter, words) in moments)
      ThingMoment(
        chapter,
        words,
        sources: [_wrote(chapter)],
        gone: gone != null && chapter >= gone,
      ),
  ],
);

MapTie _tie(String a, String b, List<(int, String)> moments) => MapTie(a, b, [
  for (final (chapter, words) in moments) TieMoment(chapter, words),
]);

final _map = BookMap(
  [
    _thing('ines', 'Inés Varga', ThingKind.person, [
      (1, 'Comes back to sell the orchard and leave the same week.'),
      (6, 'Stays for the harvest. She says it is only for the money.'),
      (13, 'Reads the letters and stops pretending she’ll go.'),
      (21, 'Signs her own name on the deed.'),
    ]),
    _thing('anton', 'Anton Varga', ThingKind.person, [
      (1, 'Her brother. He kept the trees alive and never wrote to say so.'),
      (9, 'Has borrowed against the land three times.'),
      (18, 'Tells her everything in one breath.'),
    ]),
    _thing('mirela', 'Grandmother Mirela', ThingKind.person, [
      (2, 'Everyone lowers their voice when they say her name.'),
      (12, 'Wrote forty letters and posted none of them.'),
    ]),
    _thing('teodor', 'Teodor Brandt', ThingKind.person, [
      (3, 'Wants the land, and is polite about it.'),
      (10, 'Grew up in the pickers’ hut. He knows every row.'),
      (20, 'Withdraws the offer.'),
    ]),
    _thing('lucia', 'Lucía', ThingKind.person, [
      (4, 'Runs the press and says what she thinks.'),
      (15, 'Knew about the letters all along.'),
    ]),
    _thing('orchard', 'The orchard', ThingKind.place, [
      (1, 'Eleven rows of pears nobody has pruned.'),
      (8, 'Blossoms late, all in one night.'),
      (19, 'Half of it is lost to the frost.'),
    ]),
    _thing('glasshouse', 'The glasshouse', ThingKind.place, [
      (2, 'Locked since the winter their father left.'),
      (11, 'Opened. There’s one tree inside, still bearing.'),
      (17, 'Shattered by the hail.'),
    ], gone: 17),
    _thing('letters', 'The letters', ThingKind.thing, [
      (12, 'Forty of them, in a seed box.'),
      (14, 'All addressed to Teodor’s mother.'),
    ]),
    _thing('deed', 'The deed', ThingKind.thing, [
      (3, 'Has two names on it, and one is crossed out.'),
      (21, 'Three names now.'),
    ]),
    _thing('elka', 'Elka Brandt', ThingKind.person, [
      (10, 'Teodor’s mother. She left the valley overnight.'),
      (14, 'Mirela’s closest friend, and the one she wronged.'),
    ]),
  ],
  [
    _tie('ines', 'anton', [
      (1, 'won’t call him'),
      (6, 'works beside'),
      (9, 'stops trusting'),
      (18, 'forgives'),
    ]),
    _tie('ines', 'orchard', [
      (1, 'wants to sell'),
      (6, 'harvests'),
      (21, 'keeps'),
    ]),
    _tie('ines', 'teodor', [(3, 'bargains with'), (16, 'asks for help')]),
    _tie('anton', 'deed', [(9, 'hid it')]),
    _tie('mirela', 'glasshouse', [(2, 'locked it')]),
    _tie('mirela', 'letters', [(12, 'wrote them')]),
    _tie('letters', 'elka', [(14, 'meant for')]),
    _tie('teodor', 'elka', [(10, 'her son')]),
    _tie('lucia', 'ines', [(4, 'argues with'), (15, 'tells the truth')]),
    _tie('teodor', 'orchard', [(3, 'wants to buy'), (20, 'lets it go')]),
    _tie('ines', 'letters', [(13, 'reads them')]),
  ],
);

final novelSample = NotebookSample(
  title: 'The Glass Orchard',
  place: 'Chapters 11 and 12',
  primary: const HSLColor.fromAHSL(1, 158, .52, .5),
  accent: const HSLColor.fromAHSL(1, 18, .78, .5),
  finished: FinishedBook(
    notes: 64,
    made: [
      Statement(
        'Inés comes home to sell the orchard and finds out she’s the only one '
        'who can forgive what it cost. Nobody in this family lies. They just '
        'stop talking.',
        sources: [_said(21), _wrote(13), _wrote(18)],
      ),
    ],
    map: _map,
    wondered: [
      Wondered(
        'q1',
        Statement(
          'Why has nobody opened the glasshouse?',
          sources: [_asked(2)],
        ),
        answer: Statement(
          'Mirela locked it to keep one tree alive, the one Elka planted.',
          sources: [_book(11)],
        ),
      ),
      Wondered(
        'q2',
        Statement('Who is crossed out on the deed?', sources: [_asked(3)]),
        answer: Statement(
          'Elka Brandt. The orchard was half hers.',
          sources: [_book(14)],
        ),
      ),
      Wondered(
        'q3',
        Statement(
          'Does Teodor know what his mother lost?',
          sources: [_asked(10)],
        ),
        answer: Statement(
          'He knew before he made his first offer.',
          sources: [_book(20)],
        ),
      ),
      Wondered(
        'q4',
        Statement('Where did their father go?', sources: [_asked(2)]),
      ),
    ],
    changed: [
      ChangedMind(
        'c1',
        'Teodor',
        Statement(
          'He’s the villain. He’s far too polite.',
          sources: [_said(3)],
        ),
        Statement(
          'He’s the only one who loved the trees as trees.',
          sources: [_wrote(20)],
        ),
      ),
    ],
    meets: [
      BookMeeting(
        'm1',
        'tide',
        'What the Tide Keeps',
        Statement(
          'Both families bury a wrong instead of naming it. You called it '
          '“polite silence” in both.',
          sources: [_wrote(14), const NoteSource('t9', NoteOrigin.wrote)],
        ),
      ),
    ],
  ),
  scraps: [
    Scrap('1', 'The key had been on its hook for thirty years.', _line(11)),
    Scrap('2', 'she locked it because she couldn’t throw it away', _said(11)),
    Scrap('3', 'Who planted the tree inside?', _asked(11)),
    Scrap('4', 'Forty letters, and not one stamp.', _line(12)),
    Scrap('5', 'Anton knew where the key was the whole time', _said(11)),
  ],
  tidied: const [
    TidiedNote(
      id: 'n1',
      kind: TidiedKind.idea,
      title: 'Mirela keeps what she can’t mend',
      from: {'1', '2', '4'},
      linkedTo: 'Silence in this family',
    ),
    TidiedNote(
      id: 'n2',
      kind: TidiedKind.person,
      title: 'He watched her look for the key',
      from: {'5'},
      about: 'Anton and Inés',
    ),
    TidiedNote(
      id: 'n3',
      kind: TidiedKind.question,
      title: 'Who planted the tree in the glasshouse?',
      from: {'3'},
    ),
  ],
  spoken: [
    (
      said:
          'I think she locked the glasshouse because she couldn’t throw it '
          'away',
      note: 'Mirela locked the glasshouse because she couldn’t throw it away.',
    ),
    (
      said: 'nobody in this family lies they just stop talking',
      note: 'Nobody in this family lies. They just stop talking.',
    ),
  ],
  sheet: const SheetNote(
    id: 's',
    title: 'Why the glasshouse stayed locked',
    short: 'it held the one thing she was sorry for.',
    points: [
      SheetPoint(
        'p1',
        'Mirela kept Elka’s tree alive for thirty years and told no one.',
        question: 'What was inside?',
        heading: 'A tree as an apology',
      ),
      SheetPoint(
        'p2',
        'Anton knew where the key was. He watched Inés search for a week.',
        question: 'Who else knew?',
        heading: 'Silence runs in the family',
      ),
    ],
  ),
  rules: const [
    NoteRule('r1', 'Skip minor characters'),
    NoteRule('r2', 'Write down what Mirela hides', only: 'The Glass Orchard'),
  ],
  suggestion: 'Keep my notes short',
);
