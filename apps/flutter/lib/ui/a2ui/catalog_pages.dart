import 'package:material_ui/material_ui.dart';

import '../cards/deck.dart';
import '../cards/fork.dart';
import '../cards/mixer.dart';
import '../cards/models.dart';
import '../cards/plan.dart';
import '../cards/portrait.dart';
import '../cards/quiz.dart';
import '../cards/recap.dart';
import '../cards/shell.dart';
import '../cards/tile.dart';
import '../cards/vignette.dart';
import 'story_card.dart';

final pageCards = [
  storyCard(
    'TileGrid',
    (p, _) => TileGrid(
      tiles: p.rows('tiles'),
      open: (id) {
        p.write('chosen', id);
        p.send('onOpen');
      },
    ),
    values: ['tiles', 'chosen'],
    actions: ['onOpen'],
  ),
  storyCard(
    'Suggestions',
    (p, _) => Suggestions(
      items: p.words('items'),
      ask: (text) {
        p.write('chosen', text);
        p.send('onAsk');
      },
    ),
    values: ['items', 'chosen'],
    actions: ['onAsk'],
  ),
  storyCard(
    'Scene',
    (p, _) => ClipRRect(
      borderRadius: BorderRadius.circular(28),
      child: SizedBox(
        height: p.number('height') ?? 240,
        child: Vignette(p.string('scene') ?? 'castle'),
      ),
    ),
    values: ['scene', 'height'],
  ),
  storyCard(
    'Recap',
    (p, _) => Recap(
      pages: p.rows('pages'),
      page: p.whole('page'),
      turn: (n) => p.write('page', n),
      done: () => p.send('onDone'),
      closing: p.string('closing') ?? 'Keep reading',
    ),
    values: ['pages', 'page', 'closing'],
    actions: ['onDone'],
  ),
  storyCard(
    'Quiz',
    (p, _) => Quiz(
      question: p.string('question') ?? '',
      options: p.words('options'),
      picked: p.whole('picked', -1),
      answer: p.whole('answer', -1),
      note: p.string('note') ?? '',
      number: p.whole('number', 1),
      total: p.whole('total', 1),
      marks: p.list('marks'),
      pick: (i) {
        p.write('picked', i);
        p.send('onAnswer');
      },
      next: () => p.send('onNext'),
    ),
    values: [
      'question',
      'options',
      'picked',
      'answer',
      'note',
      'number',
      'total',
      'marks',
    ],
    actions: ['onAnswer', 'onNext'],
  ),
  storyCard(
    'Score',
    (p, _) => Score(
      right: p.whole('right'),
      total: p.whole('total', 1),
      title: p.string('title') ?? '',
      note: p.string('note') ?? '',
    ),
    values: ['right', 'total', 'title', 'note'],
  ),
  storyCard(
    'Deck',
    (p, _) => Deck(
      cards: p.rows('cards'),
      index: p.whole('index'),
      sort: (knew) {
        p.write('knew', knew);
        p.write('index', p.whole('index') + 1);
        p.send('onSort');
      },
    ),
    values: ['cards', 'index', 'knew'],
    actions: ['onSort'],
  ),
  storyCard(
    'FinishPlan',
    (p, _) => FinishPlan(
      minutes: p.whole('minutes', 20),
      left: p.whole('left', 60),
      today: DateTime.tryParse(p.string('today') ?? '') ?? DateTime.now(),
      started: p.boolean('started') ?? false,
      change: (n) => p.write('minutes', n),
      start: () {
        p.write('started', true);
        p.send('onStart');
      },
    ),
    values: ['minutes', 'left', 'today', 'started'],
    actions: ['onStart'],
  ),
  storyCard(
    'MoodMixer',
    (p, _) => MoodMixer(
      books: p.rows('books'),
      moods: p.rows('moods'),
      levels: switch (p.value('levels')) {
        final Fields f => f,
        _ => const {},
      },
      change: (mood, level) => p.write('levels', {
        ...?(p.value('levels') as Fields?)?.cast<String, Object?>(),
        mood: level,
      }),
      choose: (title) {
        p.write('chosen', title);
        p.send('onChoose');
      },
    ),
    values: ['books', 'moods', 'levels', 'chosen'],
    actions: ['onChoose'],
  ),
  storyCard(
    'Portrait',
    (p, _) => Portrait(
      name: p.string('name') ?? ' ',
      role: p.string('role') ?? '',
      color: hueFor(p.string('person') ?? ''),
      states: p.rows('states'),
      chapter: p.whole('chapter', 1),
    ),
    values: ['name', 'role', 'person', 'states', 'chapter'],
  ),
  storyCard(
    'Presence',
    (p, _) => Presence(
      title: p.string('title') ?? '',
      levels: [for (final n in p.list('levels')) n is num ? n.toDouble() : 0.0],
      chapter: p.whole('chapter', 1),
      place: p.whole('place', 1),
      color: hueFor(p.string('person') ?? ''),
      move: (n) => p.write('chapter', n),
    ),
    values: ['title', 'levels', 'chapter', 'place', 'person'],
  ),
  storyCard(
    'Passage',
    (p, _) => Passage(
      text: p.string('text') ?? '',
      source: p.string('source') ?? '',
      mark: p.string('mark') ?? '',
      open: p.action('onOpen') == null ? null : () => p.send('onOpen'),
    ),
    values: ['text', 'source', 'mark'],
    actions: ['onOpen'],
  ),
  storyCard(
    'Versus',
    (p, _) => Versus(
      left: p.string('left') ?? ' ',
      right: p.string('right') ?? ' ',
      rows: p.rows('rows'),
    ),
    values: ['left', 'right', 'rows'],
  ),
  storyCard(
    'Fork',
    (p, _) => Fork(
      moment: p.string('moment') ?? '',
      scene: p.string('scene') ?? 'castle',
      source: p.string('source') ?? '',
      choices: p.rows('choices'),
      picked: p.whole('picked', -1),
      pick: (i) {
        p.write('picked', i);
        p.send('onPick');
      },
    ),
    values: ['moment', 'scene', 'source', 'choices', 'picked'],
    actions: ['onPick'],
  ),
  storyCard(
    'Ripples',
    (p, _) => Ripples(
      title: p.string('title') ?? '',
      story: p.string('story') ?? '',
      changes: p.rows('changes'),
    ),
    values: ['title', 'story', 'changes'],
  ),
];
