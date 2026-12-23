import 'package:a2ui_flutter/a2ui_flutter.dart';

import '../cards/deeptime.dart';
import '../cards/hearth.dart';
import '../cards/heldtree.dart';
import '../cards/meter.dart';
import '../cards/models.dart';
import '../cards/notelock.dart';
import '../cards/prism.dart';
import '../cards/roomtv.dart';
import '../cards/verdict.dart';
import 'story_card.dart';

Fields fieldsOf(Object? value) => value is Fields ? value : const {};

final wideCards = <ComponentImplementation>[
  storyCard(
    'DeepTime',
    (p, _) => DeepTime(
      eras: p.rows('eras'),
      from: p.number('from') ?? 0,
      to: p.number('to') ?? 1,
      unit: p.string('unit') ?? '',
      count: p.string('count') ?? '',
      last: p.string('last') ?? '',
      lastNote: p.string('lastNote') ?? '',
      hint: p.string('hint') ?? '',
      closing: p.string('closing') ?? '',
    ),
    values: [
      'eras',
      'from',
      'to',
      'unit',
      'count',
      'last',
      'lastNote',
      'hint',
      'closing',
    ],
  ),
  storyCard(
    'StoodThere',
    (p, _) => StoodThere(
      where: p.string('where') ?? '',
      setting: p.string('setting') ?? '',
      moments: p.rows('moments'),
      choices: p.words('choices'),
      chosen: p.string('chosen') ?? '',
      meter: fieldsOf(p.value('meter')),
      after: fieldsOf(p.value('after')),
      choose: (c) => p.write('chosen', c),
    ),
    values: [
      'where',
      'setting',
      'moments',
      'choices',
      'chosen',
      'meter',
      'after',
    ],
  ),
  storyCard(
    'HeldTree',
    (p, _) => HeldTree(
      claims: p.rows('claims'),
      at: p.whole('at'),
      choose: (n) => p.write('at', n),
    ),
    values: ['claims', 'at'],
  ),
  storyCard(
    'Meter',
    (p, _) => Meter(
      title: p.string('title') ?? '',
      poet: p.string('poet') ?? '',
      lines: p.rows('lines'),
      show: p.string('show') ?? '',
    ),
    values: ['title', 'poet', 'lines', 'show'],
  ),
  storyCard(
    'Prism',
    (p, _) => Prism(
      title: p.string('title') ?? '',
      word: p.string('word') ?? '',
      meaning: p.string('meaning') ?? '',
      versions: p.rows('versions'),
      at: p.whole('at'),
      choose: (n) => p.write('at', n),
    ),
    values: ['title', 'word', 'meaning', 'versions', 'at'],
  ),
  storyCard(
    'Hearth',
    (p, _) => Hearth(
      question: p.string('question') ?? '',
      voices: p.rows('voices'),
      speaking: p.whole('speaking'),
      words: p.string('words') ?? '',
      quoted: p.boolean('quoted') ?? false,
      source: p.string('source') ?? '',
      lean: p.string('lean') ?? '',
      choose: (n) {
        p.write('speaking', n);
        p.send('onTurn');
      },
    ),
    values: [
      'question',
      'voices',
      'speaking',
      'words',
      'quoted',
      'source',
      'lean',
    ],
    actions: ['onTurn'],
  ),
  storyCard(
    'RoomTv',
    (p, _) => RoomTv(
      place: p.string('place') ?? '',
      scene: p.value('scene'),
      question: p.string('question') ?? '',
      later: p.string('later') ?? '',
      places: p.rows('places'),
      guests: p.rows('guests'),
      mine: p.whole('mine'),
      shown: p.boolean('shown') ?? false,
      pick: (n) => p.write('mine', n),
      show: () => p.write('shown', !(p.boolean('shown') ?? false)),
    ),
    values: [
      'place',
      'scene',
      'question',
      'later',
      'places',
      'guests',
      'mine',
      'shown',
    ],
  ),
  storyCard(
    'NoteLock',
    (p, _) => NoteLock(
      from: p.string('from') ?? '',
      page: p.whole('page'),
      theirs: p.whole('theirs'),
      mine: p.whole('mine'),
      total: p.whole('total', 1),
      note: p.string('note') ?? '',
      passage: p.string('passage') ?? '',
      move: (n) => p.write('mine', n),
    ),
    values: ['from', 'page', 'theirs', 'mine', 'total', 'note', 'passage'],
  ),
];
