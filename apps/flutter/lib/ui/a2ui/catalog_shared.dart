import 'package:a2ui_flutter/a2ui_flutter.dart';

import '../cards/ask_bar.dart';
import '../cards/recap.dart';
import '../cards/source.dart';
import 'story_card.dart';

final sharedCards = <ComponentImplementation>[
  storyCard(
    'AskBar',
    (p, _) => AskBar(
      items: p.words('items'),
      hint: p.string('hint') ?? 'Change it, or ask why',
      ask: (text) {
        p.write('said', text);
        p.send('onAsk');
      },
    ),
    values: ['items', 'hint', 'said'],
    actions: ['onAsk'],
  ),
  storyCard(
    'Button',
    (p, _) => BigButton(
      p.string('label') ?? '',
      () => p.send('onPress'),
      quiet: p.boolean('quiet') ?? false,
    ),
    values: ['label', 'quiet'],
    actions: ['onPress'],
  ),
  storyCard(
    'Source',
    (p, _) => SourceMark(
      SourceKind.named(p.string('kind')),
      detail: p.string('detail'),
    ),
    values: ['kind', 'detail'],
  ),
];
