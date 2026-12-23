import 'package:a2ui_flutter/a2ui_flutter.dart';

import '../cards/idea_atlas.dart';
import '../cards/keepsake.dart';
import '../cards/poster.dart';
import 'story_card.dart';

final keepCards = <ComponentImplementation>[
  storyCard(
    'KeepsakeShelf',
    (p, _) => KeepsakeShelf(
      items: p.rows('items'),
      at: p.whole('at'),
      pick: (n) => p.write('at', n),
    ),
    values: ['items', 'at'],
  ),
  storyCard(
    'PosterWall',
    (p, _) => PosterWall(
      styles: p.rows('styles'),
      scene: p.value('scene'),
      quote: p.string('quote') ?? '',
      source: p.string('source') ?? '',
      save: () => p.send('onSave'),
    ),
    values: ['styles', 'scene', 'quote', 'source'],
    actions: ['onSave'],
  ),
  storyCard(
    'IdeaAtlas',
    (p, _) => IdeaAtlas(
      notes: p.rows('notes'),
      links: p.rows('links'),
      guesses: p.rows('guesses'),
      answer: (i, keep) {
        final known = p.value('answers');
        p.write('answers', {if (known is Map) ...known, '$i': keep});
        p.send('onAnswer');
      },
    ),
    values: ['notes', 'links', 'guesses', 'answers'],
    actions: ['onAnswer'],
  ),
];
