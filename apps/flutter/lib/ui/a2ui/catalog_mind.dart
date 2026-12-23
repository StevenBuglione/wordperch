import 'package:a2ui_flutter/a2ui_flutter.dart';

import '../cards/desk.dart';
import '../cards/essay.dart';
import '../cards/mind_kit.dart';
import '../cards/models.dart';
import '../cards/note_talk.dart';
import '../cards/opinion.dart';
import '../cards/say_it.dart';
import 'catalog_mind_keep.dart';
import 'catalog_mind_learn.dart';
import 'catalog_mind_tools.dart';
import 'story_card.dart';

Fields fieldsOf(Object? value) => value is Fields ? value : const {};

final mindCards = <ComponentImplementation>[
  ...learnCards,
  ...toolCards,
  ...keepCards,
  storyCard(
    'FullPage',
    (p, children) => FullPage(
      title: p.string('title'),
      note: p.string('note'),
      cover: p.string('cover'),
      dock: children('dock'),
      body: children('children'),
    ),
    values: ['title', 'note', 'cover'],
    children: ['children', 'dock'],
  ),
  storyCard(
    'NoteTalk',
    (p, _) => NoteTalk(
      note: fieldsOf(p.value('note')),
      other: fieldsOf(p.value('other')),
      question: p.string('question') ?? '',
      reply: p.string('reply') ?? '',
    ),
    values: ['note', 'other', 'question', 'reply'],
  ),
  storyCard(
    'LiveProse',
    (p, _) => LiveProse(
      text: p.string('text') ?? '',
      facts: p.rows('facts'),
      chapter: p.whole('chapter', 1),
    ),
    values: ['text', 'facts', 'chapter'],
  ),
  storyCard(
    'ThinkingDesk',
    (p, _) => ThinkingDesk(
      cards: p.rows('cards'),
      groups: p.rows('groups'),
      mode: p.string('mode') ?? 'loose',
      missing: fieldsOf(p.value('missing')),
      moved: () => p.send('onMove'),
    ),
    values: ['cards', 'groups', 'mode', 'missing'],
    actions: ['onMove'],
  ),
  storyCard(
    'OpinionPath',
    (p, _) => OpinionPath(
      notes: p.rows('notes'),
      at: p.whole('at'),
      move: (n) => p.write('at', n),
      warm: p.string('warm') ?? '',
      cold: p.string('cold') ?? '',
    ),
    values: ['notes', 'at', 'warm', 'cold'],
  ),
  storyCard(
    'SayItSort',
    (p, _) => SayItSort(
      pieces: p.rows('pieces'),
      kept: (n) {
        p.write('kept', n);
        p.send('onKeep');
      },
    ),
    values: ['pieces', 'kept'],
    actions: ['onKeep'],
  ),
  storyCard(
    'EssaySheet',
    (p, _) => EssaySheet(
      title: p.string('title') ?? '',
      claims: p.rows('claims'),
      total: p.whole('total', 4),
      question: p.string('question') ?? '',
      answers: p.words('answers'),
      answer: (i) {
        p.write('picked', i);
        p.send('onAnswer');
      },
    ),
    values: ['title', 'claims', 'total', 'question', 'answers', 'picked'],
    actions: ['onAnswer'],
  ),
];
