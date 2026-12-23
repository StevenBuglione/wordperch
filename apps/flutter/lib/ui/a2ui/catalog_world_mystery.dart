import 'package:a2ui_flutter/a2ui_flutter.dart';

import '../cards/candles.dart';
import '../cards/casetable.dart';
import '../cards/eyes.dart';
import '../cards/lastpage.dart';
import '../cards/penfriend.dart';
import 'story_card.dart';

final mysteryCards = <ComponentImplementation>[
  storyCard(
    'CaseTable',
    (p, _) => CaseTable(
      papers: p.rows('papers'),
      links: p.rows('links'),
      sorted: p.boolean('sorted') ?? false,
      tied: p.words('tied'),
      tie: (pair) {
        if (p.words('tied').contains(pair)) return;
        p.write('tied', [...p.words('tied'), pair]);
        p.send('onTie');
      },
    ),
    values: ['papers', 'links', 'sorted', 'tied'],
    actions: ['onTie'],
  ),
  storyCard(
    'Candles',
    (p, _) => Candles(
      people: p.rows('people'),
      secrets: p.rows('secrets'),
      chapter: p.whole('chapter', 1),
      secret: p.whole('secret'),
      choose: (n) => p.write('secret', n),
    ),
    values: ['people', 'secrets', 'chapter', 'secret'],
  ),
  storyCard(
    'OtherEyes',
    (p, _) => OtherEyes(
      views: p.rows('views'),
      at: p.whole('at'),
      move: (n) => p.write('at', n),
    ),
    values: ['views', 'at'],
  ),
  storyCard(
    'PenFriend',
    (p, _) => PenFriend(
      name: p.string('name') ?? '',
      limit: p.string('limit') ?? '',
      scene: p.value('scene'),
      asked: p.string('asked') ?? '',
      answer: p.string('answer') ?? '',
      source: p.string('source') ?? '',
      thinking: p.boolean('thinking') ?? false,
    ),
    values: ['name', 'scene', 'limit', 'asked', 'answer', 'source', 'thinking'],
  ),
  storyCard(
    'LastPage',
    (p, _) => LastPage(
      arcs: p.rows('arcs'),
      total: p.whole('total', 1),
      at: p.whole('at'),
      choose: (n) => p.write('at', n),
    ),
    values: ['arcs', 'total', 'at'],
  ),
  storyCard(
    'ThenNow',
    (p, _) => ThenNow(
      title: p.string('title') ?? '',
      then: p.string('then') ?? '',
      now: p.string('now') ?? '',
      when: p.string('when') ?? '',
      verdict: p.string('verdict') ?? 'changed',
    ),
    values: ['title', 'then', 'now', 'when', 'verdict'],
  ),
];
