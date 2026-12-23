import 'package:a2ui_core/a2ui_core.dart';
import 'package:a2ui_flutter/a2ui_flutter.dart';
import 'package:flutter/widgets.dart';

import '../cards/models.dart';
import '../stage/count.dart';
import '../stage/edge.dart';
import '../stage/passage.dart';
import '../stage/place.dart';
import '../stage/ties.dart';
import 'story_card.dart';

const stageCatalogId = 'https://wordperch.app/a2ui/stage/1';

final stageCatalog = CatalogImplementation(
  id: stageCatalogId,
  protocolVersion: A2uiProtocolVersion.v1_0,
  components: [_passage, _edge, _ties, _place, _count],
);

const stageProps = <String, List<String>>{
  'Passage': ['heading', 'text', 'quote', 'lifted', 'lit', 'echo', 'echoFrom'],
  'Edge': [
    'title',
    'chapters',
    'people',
    'moments',
    'deeds',
    'open',
    'lit',
    'left',
  ],
  'Ties': [
    'title',
    'nodes',
    'links',
    'focus',
    'shape',
    'blanks',
    'lit',
    'told',
  ],
  'Place': ['line', 'waters', 'ways', 'places', 'people', 'rise', 'focus'],
  'Count': [
    'line',
    'one',
    'many',
    'start',
    'every',
    'unit',
    'time',
    'end',
    'kept',
    'hidden',
    'control',
  ],
};

Map<String, Object?> stageRoot(String kind) => {
  'id': 'root',
  'component': kind,
  for (final key in stageProps[kind]!) key: {'@path': '/$key'},
};

String? _filled(String? words) =>
    words == null || words.trim().isEmpty ? null : words;

List<Offset> _points(Object? raw) => [
  if (raw is List)
    for (final at in raw)
      if (at is List && at.length > 1)
        Offset((at[0] as num).toDouble(), (at[1] as num).toDouble()),
];

final _passage = storyCard(
  'Passage',
  (p, _) => PassagePicture(
    heading: p.string('heading') ?? '',
    words: p.string('text') ?? '',
    quote: p.string('quote') ?? '',
    lifted: p.boolean('lifted') ?? false,
    lit: p.string('lit') ?? '',
    echo: _filled(p.string('echo')),
    echoFrom: _filled(p.string('echoFrom')),
  ),
  values: stageProps['Passage']!,
);

final _edge = storyCard(
  'Edge',
  (p, _) => EdgePicture(
    title: _filled(p.string('title')),
    left: p.number('left') ?? 0,
    open: _filled(p.string('open')),
    lit: p.number('lit')?.round() ?? 0,
    deeds: [
      for (final row in p.rows('deeds'))
        (chapter: row.whole('chapter'), words: row.text('words')),
    ],
    chapters: [
      for (final row in p.rows('chapters'))
        (
          number: row.whole('number'),
          title: row.text('title'),
          size: row.number('size', 1),
        ),
    ],
    people: [
      for (final row in p.rows('people').take(2))
        (
          id: row.text('id'),
          name: row.text('name'),
          on: [
            for (final hit in rowsOf(row['on']))
              (
                chapter: hit.whole('chapter'),
                at: hit['at'] == null ? null : hit.number('at'),
                much: hit.number('much', .5),
              ),
          ],
        ),
    ],
    moments: [
      for (final row in p.rows('moments'))
        (
          id: row.text('id'),
          who: {
            if (row['who'] case final List<Object?> ids)
              for (final id in ids) '$id',
          },
          chapter: row.whole('chapter'),
          at: row.number('at'),
          quote: row.text('quote'),
        ),
    ],
  ),
  values: stageProps['Edge']!,
);

final _ties = storyCard(
  'Ties',
  (p, _) => TiesPicture(
    title: _filled(p.string('title')),
    focus: _filled(p.string('focus')),
    ring: p.string('shape') == 'ring',
    blanks: p.words('blanks').toSet(),
    lit: p.words('lit').toSet(),
    told: _filled(p.string('told')),
    nodes: [
      for (final row in p.rows('nodes'))
        (
          id: row.text('id'),
          name: row.text('name'),
          detail: row.text('detail'),
          line: row.text('line'),
        ),
    ],
    links: [
      for (final row in p.rows('links'))
        (
          from: row.text('from'),
          to: row.text('to'),
          label: row.text('label'),
          cause: row.text('kind') == 'cause',
          imagined: row.text('source') == 'whatif',
        ),
    ],
  ),
  values: stageProps['Ties']!,
);

final _place = storyCard(
  'Place',
  (p, _) => PlacePicture(
    line: _filled(p.string('line')),
    rise: p.number('rise') ?? 0,
    focus: _filled(p.string('focus')),
    waters: [
      for (final row in p.rows('waters'))
        (path: _points(row['path']), width: row.number('width', 20)),
    ],
    ways: [
      for (final row in p.rows('ways'))
        (
          id: row.text('id'),
          path: _points(row['path']),
          state: row.text('state', 'there'),
        ),
    ],
    spots: [
      for (final row in p.rows('places'))
        (
          id: row.text('id'),
          name: row.text('name'),
          at: Offset(row.number('x'), row.number('y')),
          left: row.number('x') > 58,
        ),
    ],
    people: [
      for (final row in p.rows('people'))
        (id: row.text('id'), name: row.text('name'), at: row.text('at')),
    ],
  ),
  values: stageProps['Place']!,
);

final _count = storyCard('Count', (p, _) {
  final control = switch (p.value('control')) {
    final Map<Object?, Object?> row => (
      id: row.text('id', 'control'),
      label: row.text('label'),
      value: row.number('value', 2),
      min: row.number('min'),
      max: row.number('max', 10),
      step: row.number('step', 1),
      per: row.number('per', 1),
    ),
    _ => null,
  };
  return CountPicture(
    line: _filled(p.string('line')),
    one: p.string('one') ?? '',
    many: p.string('many') ?? '',
    unit: p.string('unit') ?? 'years',
    start: p.number('start') ?? 1,
    every: p.number('every') ?? 1,
    time: p.number('time') ?? 0,
    end: p.number('end') ?? 1,
    kept: p.number('kept'),
    hidden: p.boolean('hidden') ?? false,
    control: control,
    moved: (value) => p.write('control', {
      'id': control?.id,
      'label': control?.label,
      'value': value,
      'min': control?.min,
      'max': control?.max,
      'step': control?.step,
      'per': control?.per,
    }),
  );
}, values: stageProps['Count']!);
