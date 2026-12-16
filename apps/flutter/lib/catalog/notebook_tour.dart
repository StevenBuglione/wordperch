import '../app/navigation.dart';
import '../app/destination.dart';
import '../presets.dart';
import '../books.dart';
import '../features/notebook/study_deck.dart';
import '../features/notebook/journal.dart';
import '../features/notebook/paper.dart';
import '../features/notebook/references.dart';
import '../features/notebook/evidence_grid.dart';
import 'ask_tour.dart';

/// Seeking a stop creates the same local document and review session as the
/// controls. A shared display may show only the standard fictional card.
void seekNotebook(int i, AppNavigation nav, {required bool couch}) {
  final data = nav.data;
  if (i == 24 || i == 25 || i == 26 || i == 31) {
    seekAsk(switch (i) {
      24 => 21,
      25 => 26,
      26 => 27,
      _ => 30,
    }, nav);
    return;
  }
  if (i == 0 || i == 8 || i == 16 || i == 32) {
    nav.reset(Scene.notes);
    return;
  }
  if (i == 1) {
    nav.reset(Scene.blank);
    return;
  }
  final sample = switch (i) {
    4 || 22 || 28 => 'sources',
    6 => 'table',
    >= 9 && <= 15 => 'voice',
    >= 18 && <= 20 => 'compare',
    30 => 'offline',
    33 => 'card',
    >= 34 && <= 38 => 'review',
    _ => null,
  };
  final atIndex = i == 17 || i == 23 || couch && sample == 'review';
  if (i >= 27 && i <= 30) {
    seekAsk(29, nav);
    nav.select(Branch.notes);
    nav.go(Destination.editor, key: sample);
    _guide(data, i);
    return;
  }
  if (atIndex) {
    nav.reset(Scene.home, target: Destination.books, sample: sample);
  } else {
    nav.reset(
      Scene.notes,
      target: i == 7 ? Destination.outline : Destination.editor,
      sample: sample,
    );
  }
  if (i < 8) {
    _write(data, i);
  } else if (i < 16) {
    _voice(data, i);
  } else if (i < 24) {
    _library(data, i);
  } else if (i >= 34) {
    final deck = couch ? data.tvDeck : data.deck;
    deck.begin();
    deck.step = switch (i) {
      34 => ReviewStep.recall,
      36 => ReviewStep.source,
      37 => ReviewStep.explain,
      _ => ReviewStep.answer,
    };
    if (i >= 38 && !couch) deck.rate(false);
  }
}

void _write(Session s, int i) {
  final source = s.notes[1];
  s.create('The map is a clock');
  final p = s.selected..inbox = true;
  const line = 'I expected a route. Elin gave Mara a way to read time.';
  p.seed(
    Paper([
      Piece(
        BlockKind.paragraph,
        content: line,
        runs: [
          {
            'end': line.length,
            'marks': {'italic': true},
          },
        ],
      ),
      excerpt(0, 7, passage),
      if (i >= 3) ...[
        Piece(
          BlockKind.heading,
          content: 'A different measure',
          meta: {'level': 2},
        ),
        Piece(
          BlockKind.paragraph,
          content:
              'The marks on the map count the hours left before the crossing.',
        ),
        backlink(s.original),
      ],
      if (i >= 5)
        Piece(
          BlockKind.checklist,
          content: 'Compare the map with Jory’s watch.',
          meta: {'checked': false},
        ),
      if (i >= 6) ...[
        Piece(
          BlockKind.heading,
          content: 'What gives time its value?',
          meta: {'level': 2},
        ),
        EvidenceGrid.from([
          ['Observation', 'Evidence', 'Source'],
          ['A deadline', 'The gate closes at high tide.', 'Chapter six'],
        ]).block,
      ],
    ]),
  );
  if (i == 4) p.links.add(source);
}

void _voice(Session data, int i) {
  final page = data.original;
  final session = data.journal.writer(page);
  final m = page.manuscript;
  m.caret(0);
  if (i >= 10) session.start();
  if (i >= 11) {
    session.propose(
      'Make a section and add a question: The price of waiting',
      data.notes,
    );
    final block = m.content.parts.first;
    m.update(
      0,
      Piece(
        BlockKind.paragraph,
        content: '${block.content} I want to remember that distinction.',
      ),
    );
  }
  if (i >= 12) session.interrupt();
  if (i >= 13) session.propose('Just link A map that tells time', data.notes);
  if (i >= 14) session.apply();
  if (i >= 15) {
    session.undo();
    session.expanded = true;
  }
}

void _library(Session data, int i) {
  final j = data.journal, story = data.original, science = data.notes[2];
  j.search('hour after the bell');
  if (i >= 18) {
    j.save('An hour after the bell');
    j.choose(Shelf.all);
  }
  if (i >= 19) story.links.add(science);
  if (i >= 20) j.collect('Time and trust', [story, science]);
  if (i >= 21) {
    j.follow(story, science);
    data.selected = science;
  }
  if (i == 23) j.choose(Shelf.group, 'Time and trust');
}

void _guide(Session data, int i) {
  final story = data.original,
      science = data.notes.firstWhere((n) => n.book == 3);
  final sources = [story, science];
  final p = data.selected;
  final timeline = ResearchMap.of(
    [
      story,
      data.notes.firstWhere((n) => n.name == 'A map that tells time'),
      science,
    ],
    title: i == 30 ? 'Time as a promise' : 'Reading the tide',
    mode: i == 30 ? VisualMode.map : VisualMode.timeline,
  );
  if (i == 30) {
    timeline.edges
      ..[0] = (0, 1, 'Measured in hours')
      ..[1] = (0, 2, 'Limited by the tide');
    timeline.connect(1, 2, 'Predicts the crossing');
  }
  p.seed(
    Paper([
      Piece(BlockKind.paragraph, content: p.body.text),
      Piece(
        BlockKind.paragraph,
        content:
            'I want to compare a physical limit with a choice someone makes.',
      ),
      if (i >= 29) timeline.block,
      ResearchMap.of(sources, title: 'Reading the tide').block,
      if (i >= 29)
        Piece(
          BlockKind.prompt,
          content: 'How would Mara know when the last safe crossing begins?',
          meta: {'answer': 'Read the tide marks on the map.'},
        ),
      Piece(BlockKind.paragraph),
    ]),
  );
  p.links.addAll(sources);
}
