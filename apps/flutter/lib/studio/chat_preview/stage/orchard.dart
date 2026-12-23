import 'dart:math' as math;

import '../../../domain/stage_event.dart';
import 'script.dart';

List<Map<String, Object?>> named(String where) => [
  for (final part in where.split(';'))
    if (part.trim().split(':') case [final chapter, final span])
      if (span.split('-').map(double.parse).toList() case [
        final from,
        final to,
        final much,
      ])
        for (var at = from; at <= to; at += .045)
          {
            'chapter': int.parse(chapter),
            'at': at,
            'much':
                much *
                (.62 +
                    .38 * math.sin(at * 37 + int.parse(chapter) * 2.3).abs()),
          },
];

const _chapters = [
  {'number': 1, 'title': 'The wall', 'size': 9},
  {'number': 2, 'title': 'First frost', 'size': 7},
  {'number': 3, 'title': 'Grafting', 'size': 11},
  {'number': 4, 'title': 'September', 'size': 8},
  {'number': 5, 'title': 'The ladder', 'size': 10},
  {'number': 6, 'title': 'Smoke', 'size': 6},
  {'number': 7, 'title': 'The long table', 'size': 12},
  {'number': 8, 'title': 'Windfall', 'size': 9},
  {'number': 9, 'title': 'What the wall kept', 'size': 5},
];

final _tomas = {
  'id': 'tomas',
  'name': 'Tomas',
  'on': named('1:.5-.8-.5;3:.1-.75-.95;4:.55-.95-.7;5:.35-.8-.8;8:.2-.4-.4'),
};
final _ruth = {
  'id': 'ruth',
  'name': 'Ruth',
  'on': named(
    '1:.0-.72-.8;2:.2-.9-.7;3:.6-.8-.5;4:.1-.95-1;5:.6-.78-.6;7:.0-.95-.9;9:.3-.7-.6',
  ),
};
final _idris = {
  'id': 'idris',
  'name': 'Idris',
  'on': named('2:.1-.5-.6;5:.4-1-.9;6:.0-.95-1;7:.4-.7-.6'),
};
final _nell = {
  'id': 'nell',
  'name': 'Nell',
  'on': named(
    '1:.0-.95-1;2:.0-.95-.8;3:.0-.9-1;4:.3-.7-.6;5:.1-.9-.7;6:.2-.8-.8;7:.0-.9-.9;8:.0-.95-1;9:.0-.95-1',
  ),
};

const _moments = [
  {
    'id': 'wages',
    'who': ['tomas', 'ruth'],
    'chapter': 4,
    'at': .72,
    'quote':
        'Ruth paid him in September, as she always had, and neither of them spoke of the letter.',
  },
  {
    'id': 'graft',
    'who': ['tomas', 'nell'],
    'chapter': 3,
    'at': .32,
    'quote':
        'Cut where it hurts the tree least, Tomas told her, and then be quick.',
  },
  {
    'id': 'ladder',
    'who': ['tomas', 'idris'],
    'chapter': 5,
    'at': .62,
    'quote':
        'The ladder was where Tomas always left it, and it was the only thing not burning.',
  },
  {
    'id': 'wall',
    'who': ['nell', 'ruth'],
    'chapter': 1,
    'at': .1,
    'quote': 'The last pomegranate hung above the wall, just out of reach.',
  },
];

const _deeds = [
  {'chapter': 1, 'words': 'He mends the wall after the frost'},
  {'chapter': 3, 'words': 'He teaches Nell to graft'},
  {'chapter': 4, 'words': 'He takes his wages from Ruth'},
  {'chapter': 5, 'words': 'His ladder is found at the fire'},
  {'chapter': 8, 'words': 'He picks up the windfalls alone'},
];

Map<String, Object?> _edge(
  List<Object?> people, [
  String open = '',
  int lit = 0,
  bool told = false,
]) => {
  'deeds': told ? _deeds : const <Object?>[],
  'lit': lit,
  'chapters': _chapters,
  'people': people,
  'moments': _moments,
  'open': open,
  'left': .44,
};

const _names = {
  'tomas': {
    'id': 'tomas',
    'name': 'Tomas',
    'detail': 'Keeper of the orchard',
    'line': 'Tomas talked to the trees in winter and to no one in summer.',
  },
  'ruth': {
    'id': 'ruth',
    'name': 'Ruth',
    'detail': 'Owns the orchard',
    'line': 'Ruth counted the trees every morning, as if one might have left.',
  },
  'nell': {
    'id': 'nell',
    'name': 'Nell',
    'detail': 'Ruth’s daughter',
    'line':
        'Cut where it hurts the tree least, Tomas told her, and then be quick.',
  },
  'idris': {
    'id': 'idris',
    'name': 'Idris',
    'detail': 'Ruth’s son, Nell’s brother',
    'line':
        'Idris left by the kitchen door whenever Tomas came in by the other.',
  },
};

Map<String, Object?> _link(String from, String to, String label) => {
  'from': from,
  'to': to,
  'label': label,
  'kind': 'tie',
};

const _sides = {
  'tomas': {
    'ruth': 'He keeps her trees',
    'nell': 'He taught her to graft',
    'idris': 'They haven’t spoken since the fire',
  },
  'idris': {
    'tomas': 'They haven’t spoken since the fire',
    'nell': 'She’s his sister',
    'ruth': 'She’s his mother',
  },
};

Map<String, Object?> _web(
  List<String> who,
  String focus, {
  List<String> lit = const [],
  String told = '',
  String? say,
}) => {
  'lit': lit,
  'told': told,
  'nodes': [for (final id in who) _names[id]],
  'links': [
    for (final id in who)
      if (id != focus)
        _link(
          focus,
          id,
          id == 'tomas' ? say ?? _sides[focus]![id]! : _sides[focus]![id]!,
        ),
    if (who.contains('nell') && focus != 'nell' && focus != 'ruth')
      _link('ruth', 'nell', ''),
    if (focus == 'tomas' && who.contains('idris')) ...[
      _link('ruth', 'idris', ''),
      _link('nell', 'idris', ''),
    ],
    if (focus == 'idris') ...[
      _link('tomas', 'ruth', ''),
      _link('tomas', 'nell', ''),
    ],
  ],
  'focus': focus,
  'shape': 'web',
};

final orchardScript = StageScript(
  title: 'Who’s Tomas?',
  book: 'v2',
  reached: const {'chapter': 9, 'progressPercent': 56},
  cues: {
    'edge': cue(
      'edge',
      'Edge',
      'Tomas is named in 5 of the 9 chapters read so far: 1, 3, 4, 5 and 8.',
      _edge([_tomas]),
    ),
    for (final deed in _deeds)
      'in${deed['chapter']}': cue(
        'edge',
        'Edge',
        'Tomas in chapter ${deed['chapter']}: ${deed['words']}.',
        _edge([_tomas], '', deed['chapter']! as int, true),
        source: StageSource.reading,
        chapter: deed['chapter'] as int?,
      ),
    'ruth': cue(
      'ties',
      'Ties',
      'Tomas works for Ruth, who owns the orchard.',
      _web(['tomas', 'ruth'], 'tomas', lit: ['tomas', 'ruth']),
      source: StageSource.reading,
      chapter: 4,
      from: 'tomas',
    ),
    'nell': cue(
      'ties',
      'Ties',
      'Tomas works for Ruth, and taught her daughter Nell.',
      _web(['tomas', 'ruth', 'nell'], 'tomas', lit: ['tomas', 'nell']),
      source: StageSource.reading,
      chapter: 3,
    ),
    'three': cue(
      'ties',
      'Ties',
      'Tomas works for Ruth, taught Nell, and isn’t speaking to Idris.',
      _web(
        ['tomas', 'ruth', 'nell', 'idris'],
        'tomas',
        lit: ['tomas', 'idris'],
      ),
      source: StageSource.reading,
      chapter: 5,
    ),
    'idris': cue(
      'ties',
      'Ties',
      'Idris is Ruth’s son and Nell’s brother. He and Tomas aren’t speaking.',
      _web(
        ['tomas', 'ruth', 'nell', 'idris'],
        'idris',
        lit: ['tomas', 'idris'],
      ),
      source: StageSource.reading,
      chapter: 5,
    ),
    for (final (name, say) in const [
      ('ladder', 'He found Tomas’s ladder at the barn'),
      ('silent', 'He’s never asked about it'),
    ])
      name: cue(
        'ties',
        'Ties',
        'Idris and Tomas: $say.',
        _web(
          ['tomas', 'ruth', 'nell', 'idris'],
          'idris',
          lit: ['tomas', 'idris'],
          say: say,
        ),
        source: StageSource.reading,
        chapter: 5,
      ),
    'family': cue(
      'ties',
      'Ties',
      'Idris hasn’t told Nell, his sister, or Ruth, his mother.',
      _web(
        ['tomas', 'ruth', 'nell', 'idris'],
        'idris',
        lit: ['idris', 'nell', 'ruth'],
      ),
      source: StageSource.reading,
      chapter: 5,
    ),
    'told': cue(
      'ties',
      'Ties',
      'Ruth, in chapter 1: Ruth counted the trees every morning, as if one might have left.',
      _web(
        ['tomas', 'ruth', 'nell', 'idris'],
        'idris',
        lit: ['ruth'],
        told: 'ruth',
      ),
      source: StageSource.quoted,
      chapter: 1,
      quote: 'Ruth counted the trees every morning, as if one might have left.',
    ),
    'both': cue(
      'edge',
      'Edge',
      'Tomas and Ruth are on the same pages in chapters 1, 3, 4 and 5.',
      _edge([_tomas, _ruth]),
      from: 'ruth',
    ),
    'wages': cue(
      'edge',
      'Edge',
      'Chapter 4: Ruth paid him in September, as she always had, and neither of them spoke of the letter.',
      _edge([_tomas, _ruth], 'wages'),
      source: StageSource.quoted,
      chapter: 4,
      quote: _moments.first['quote'] as String?,
    ),
  },
  beats: const [
    Beat(
      '[[edge]]Tomas. He’s been here since the first chapter, though never for long. Let me look back at what he’s done.',
      reads: [1, 3, 4, 5],
      then:
          '[[in1]]You met him mending the wall after the first frost. [[in3]]Later he teaches Nell to graft, and he’s gentler with her than with anyone. [[in4]]In September he takes his wages from Ruth and says nothing. [[in5]]And then there’s the fire, and it’s his ladder they find. [[ruth]]He keeps the trees for Ruth. [[nell]]He taught Nell to graft when she was nine. [[three]]And Idris hasn’t said a word to him since the fire.',
      asked: 'Who’s Tomas again? I’ve lost track of him.',
      think: 700,
    ),
    Beat(
      '[[idris]]Because of the fire. [[ladder]]Idris was first to the barn that night, and the ladder was standing just where Tomas always left it. [[silent]]He’s never asked about it out loud. [[family]]Not to his sister, and not to Ruth.',
      asked: 'Why aren’t they speaking?',
      think: 1100,
    ),
    Beat(
      '[[told]]That’s how you first meet her. Counting. [[wait 700]][[both]]She and Tomas share a lot of pages, and they never once argue. [[wages]]This is the closest they come. It’s wages day, and there’s a letter that neither of them will mention.',
      touch: 'ruth',
      think: 350,
    ),
    Beat(
      '[[leave edge]]The book hasn’t said yet. You’ve met it exactly once, in that line. I’d watch who goes quiet when the post comes.',
      asked: 'What letter?',
    ),
  ],
  known: {
    for (final (person, said) in [
      (_tomas, 'Tomas. Here’s everywhere you’ve met him.'),
      (_ruth, 'Ruth. Here’s everywhere you’ve met her.'),
      (_nell, 'Nell. She’s hardly ever off the page.'),
      (_idris, 'Idris. Here’s everywhere you’ve met him.'),
    ])
      '${person['id']}': (
        said,
        cue(
          'edge',
          'Edge',
          '${person['name']}, in the chapters read so far.',
          _edge([person]),
          from: '${person['id']}',
        ),
      ),
    for (final moment in _moments)
      '${moment['id']}': (
        'This is that page.',
        cue(
          'edge',
          'Edge',
          'Chapter ${moment['chapter']}: ${moment['quote']}',
          _edge([
            for (final person in [_tomas, _ruth, _nell, _idris])
              if ((moment['who']! as List<Object?>).contains(person['id']))
                person,
          ], '${moment['id']}'),
          source: StageSource.quoted,
          chapter: moment['chapter'] as int?,
          quote: moment['quote'] as String?,
        ),
      ),
  },
);
