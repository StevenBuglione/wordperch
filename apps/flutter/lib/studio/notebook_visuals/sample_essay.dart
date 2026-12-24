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

MapThing _idea(String id, String name, List<(int, String)> moments) => MapThing(
  id: id,
  name: name,
  kind: ThingKind.idea,
  moments: [
    for (final (chapter, words) in moments)
      ThingMoment(chapter, words, sources: [_wrote(chapter)]),
  ],
);

MapTie _tie(String a, String b, List<(int, String)> moments) => MapTie(a, b, [
  for (final (chapter, words) in moments) TieMoment(chapter, words),
]);

const _asks = [
  'Does a nap count, or does it have to be a whole night?',
  'Why do I remember smells but not names?',
  'Is forgetting a fault or a feature?',
  'Do children replay the day differently?',
  'What happens to a memory that is never replayed?',
  'Can you choose what gets kept?',
  'Is rereading worth anything at all?',
  'Why does cramming feel like it works?',
  'Do dreams mean the sorting is going well?',
  'How long is a good gap between two tries?',
  'Does writing by hand change anything?',
];

final essaySample = NotebookSample(
  title: 'Small Hours',
  place: 'Chapter 5',
  primary: const HSLColor.fromAHSL(1, 226, .62, .5),
  accent: const HSLColor.fromAHSL(1, 318, .52, .5),
  finished: FinishedBook(
    notes: 312,
    made: [
      Statement(
        'Sleep isn’t time off from learning. It’s when the day gets sorted, '
        'and what you tried to remember is what gets kept.',
        sources: [_wrote(9)],
      ),
      Statement(
        'Forgetting is the sorting, not the failure of it.',
        sources: [_said(6), _wrote(8)],
      ),
      for (var i = 1; i < 6; i++)
        Statement(
          'A smaller thing you kept coming back to, number $i.',
          sources: [_wrote(i)],
        ),
    ],
    map: BookMap(
      [
        _idea('memory', 'Memory', [
          (1, 'Not a recording. It’s rebuilt each time you use it.'),
          (6, 'Kept in two places, a quick one and a slow one.'),
        ]),
        _idea('deep', 'Deep sleep', [
          (2, 'Comes early in the night.'),
          (4, 'When facts move from the quick store to the slow one.'),
        ]),
        _idea('dream', 'Dreaming sleep', [
          (3, 'Comes toward morning.'),
          (7, 'Joins new things to old ones, often oddly.'),
        ]),
        _idea('forget', 'Forgetting', [
          (2, 'Looks like the enemy.'),
          (6, 'It’s how the brain makes room.'),
        ]),
        _idea('replay', 'Replay', [
          (4, 'The day runs again, about ten times faster.'),
        ]),
        _idea('recall', 'Testing yourself', [
          (5, 'Works better than reading it again.'),
          (8, 'Tells the night what matters.'),
        ]),
        _idea('spacing', 'Spacing it out', [
          (5, 'A gap with sleep in it beats a gap without.'),
        ]),
        _idea('light', 'Evening light', [(3, 'Pushes the whole night later.')]),
      ],
      [
        _tie('deep', 'memory', [(2, 'helps'), (4, 'stores facts in')]),
        _tie('dream', 'memory', [(3, 'colors'), (7, 'connects')]),
        _tie('forget', 'memory', [(2, 'erodes'), (6, 'makes room for')]),
        _tie('replay', 'deep', [(4, 'happens in')]),
        _tie('recall', 'replay', [(8, 'decides')]),
        _tie('recall', 'forget', [(5, 'slows')]),
        _tie('spacing', 'recall', [(5, 'strengthens')]),
        _tie('light', 'deep', [(3, 'delays')]),
        _tie('light', 'dream', [(3, 'cuts short')]),
      ],
    ),
    wondered: [
      for (final (i, question) in _asks.indexed)
        Wondered(
          'q$i',
          Statement(question, sources: [_asked(1 + i % 9)]),
          answer: i.isEven || i == 1
              ? Statement(
                  switch (i) {
                    0 => 'It counts if you reach deep sleep, about an hour.',
                    1 => 'Smell skips the usual route and lands by feeling.',
                    2 => 'A feature. Chapter 6 changed your mind on this.',
                    _ => 'Yes, a little, and only with practice.',
                  },
                  sources: [_wrote(2 + i % 8)],
                )
              : null,
        ),
    ],
    changed: [
      ChangedMind(
        'c1',
        'Forgetting',
        Statement('It’s what goes wrong.', sources: [_wrote(2)]),
        Statement(
          'It’s the work itself. You can’t sort without throwing things out.',
          sources: [_wrote(6)],
        ),
      ),
      ChangedMind(
        'c2',
        'Reading it again',
        Statement('My main way of studying.', sources: [_said(5)]),
        Statement(
          'Feels good and does little. Close the book and try.',
          sources: [_wrote(8)],
        ),
      ),
    ],
    meets: [
      BookMeeting(
        'm1',
        'desk',
        'The Untidy Desk',
        Statement(
          'It says to keep everything within reach. This one says to let most '
          'of it go. You sided with this one.',
          sources: [_wrote(6)],
        ),
      ),
    ],
  ),
  scraps: [
    Scrap(
      '1',
      'The sleeping brain rehearses what the waking one attempted.',
      _line(5),
    ),
    Scrap('2', 'so testing yourself is like leaving it a to-do list', _said(5)),
    Scrap('3', 'Rereading gave the feeling of knowing.', _line(5)),
    Scrap('4', 'Does a nap count?', _asked(5)),
    Scrap('5', 'gap has to have a night in it', _said(5)),
    for (var i = 6; i < 19; i++)
      Scrap('$i', 'Another line you marked in this chapter.', _line(5)),
  ],
  tidied: const [
    TidiedNote(
      id: 'n1',
      kind: TidiedKind.idea,
      title: 'Trying to remember tells the night what to keep',
      from: {'1', '2', '6', '7', '8'},
      linkedTo: 'What replay is for',
    ),
    TidiedNote(
      id: 'n2',
      kind: TidiedKind.idea,
      title: 'Feeling sure isn’t knowing',
      from: {'3', '9'},
    ),
    TidiedNote(
      id: 'n3',
      kind: TidiedKind.question,
      title: 'Does a nap count?',
      from: {'4'},
    ),
    TidiedNote(
      id: 'n4',
      kind: TidiedKind.idea,
      title: 'A good gap has a night in it',
      from: {'5', '10', '11', '12'},
      linkedTo: 'Spacing it out',
    ),
  ],
  spoken: const [
    (
      said:
          'so testing yourself is like leaving your brain a to do list for '
          'the night',
      note: 'Testing yourself leaves your brain a to-do list for the night.',
    ),
    (
      said: 'rereading feels like knowing but it isn’t',
      note: 'Rereading feels like knowing, but it isn’t.',
    ),
  ],
  sheet: const SheetNote(
    id: 's',
    title: 'What the night keeps',
    short: 'try to remember it before bed, then sleep.',
    points: [
      SheetPoint(
        'p1',
        'Replay favors what you struggled with, not what you read twice.',
        question: 'What gets replayed?',
        heading: 'Effort marks the page',
      ),
      SheetPoint(
        'p2',
        'Facts settle early in the night. Connections come toward morning.',
        question: 'Does the hour matter?',
        heading: 'Two kinds of sorting',
      ),
      SheetPoint(
        'p3',
        'A short night cuts the second half, so you keep the facts and lose '
            'the links.',
        question: 'What does a short night cost?',
        heading: 'The links go first',
      ),
    ],
  ),
  rules: const [
    NoteRule('r1', 'Always write down the evidence'),
    NoteRule(
      'r2',
      'Keep every note to one line',
      trouble: 'This pulls against “Always write down the evidence”.',
    ),
    NoteRule('r3', 'Ask me about it a week later'),
  ],
  suggestion: 'Put what I can try tonight at the top',
);
