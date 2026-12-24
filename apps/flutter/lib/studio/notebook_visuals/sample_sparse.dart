import 'package:material_ui/material_ui.dart';

import '../../domain/notebook_visuals/book_map.dart';
import '../../domain/notebook_visuals/finished_book.dart';
import '../../domain/notebook_visuals/note_sheet.dart';
import '../../domain/notebook_visuals/note_source.dart';
import '../../domain/notebook_visuals/tidying.dart';
import 'sample.dart';

const _kite = NoteSource('k', NoteOrigin.wrote);
const _hill = NoteSource('l', NoteOrigin.highlighted);

final sparseSample = NotebookSample(
  title: 'The Blue Kite',
  place: 'The whole book',
  primary: const HSLColor.fromAHSL(1, 205, .66, .5),
  accent: const HSLColor.fromAHSL(1, 46, .82, .5),
  finished: FinishedBook(
    notes: 3,
    made: const [
      Statement(
        'She lets the kite go on purpose. That’s the whole book.',
        sources: [_kite],
      ),
    ],
    map: BookMap(
      const [
        MapThing(
          id: 'girl',
          name: 'The girl',
          kind: ThingKind.person,
          moments: [
            ThingMoment(
              1,
              'Never named. She holds on longer than anyone else would.',
              sources: [_kite],
            ),
          ],
        ),
        MapThing(
          id: 'kite',
          name: 'The kite',
          kind: ThingKind.thing,
          moments: [
            ThingMoment(1, 'Belonged to her brother.', sources: [_hill]),
          ],
        ),
      ],
      const [
        MapTie('girl', 'kite', [TieMoment(1, 'lets it go')]),
      ],
    ),
  ),
  scraps: const [
    Scrap('1', 'The string was warm where he had held it.', _hill),
    Scrap('2', 'it was her brother’s', NoteSource('t', NoteOrigin.said)),
  ],
  tidied: const [
    TidiedNote(
      id: 'n1',
      kind: TidiedKind.idea,
      title: 'The kite was her brother’s',
      from: {'1', '2'},
    ),
  ],
  spoken: const [
    (said: 'she lets it go on purpose', note: 'She lets it go on purpose.'),
  ],
  sheet: const SheetNote(
    id: 's',
    title: 'Letting go',
    points: [SheetPoint('p1', 'She opens her hand. The wind doesn’t take it.')],
  ),
  rules: const [],
  suggestion: 'Keep the drawings I liked',
);
