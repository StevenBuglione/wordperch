import 'package:a2ui_flutter/a2ui_flutter.dart';
import 'package:material_ui/material_ui.dart';

import '../cards/guide_bar.dart';
import '../cards/landscape.dart';
import '../cards/lift_page.dart';
import 'story_card.dart';

final readCards = <ComponentImplementation>[
  storyCard(
    'Layers',
    (p, children) => Stack(
      fit: StackFit.expand,
      children: [
        for (final child in children('children'))
          AnimatedSwitcher(
            duration: const Duration(milliseconds: 620),
            switchInCurve: const Cubic(.16, 1, .3, 1),
            layoutBuilder: (now, before) =>
                Stack(fit: StackFit.expand, children: [...before, ?now]),
            transitionBuilder: (child, shown) => FadeTransition(
              opacity: shown,
              child: ScaleTransition(
                scale: Tween(begin: 1.08, end: 1.0).animate(shown),
                child: child,
              ),
            ),
            child: KeyedSubtree(key: child.key, child: child),
          ),
        Builder(
          builder: (context) => Stack(
            children: [
              Positioned(
                left: 12,
                right: 12,
                bottom: MediaQuery.paddingOf(context).bottom + 8,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: children('dock'),
                ),
              ),
            ],
          ),
        ),
      ],
    ),
    children: ['children', 'dock'],
  ),
  storyCard(
    'Landscape',
    (p, _) => Landscape(
      title: p.string('title') ?? '',
      chapters: p.rows('chapters'),
      lights: p.rows('lights'),
      threads: p.rows('threads'),
      place: p.whole('place', 1),
      chapter: p.whole('chapter'),
      thread: p.string('thread') ?? '',
      quiet: p.boolean('quiet') ?? false,
      goTo: (n) => p.write('chapter', n),
      follow: (name) => p.write('thread', name),
      read: p.action('onRead') == null ? null : () => p.send('onRead'),
    ),
    values: [
      'title',
      'chapters',
      'lights',
      'threads',
      'place',
      'chapter',
      'thread',
      'quiet',
    ],
    actions: ['onRead'],
  ),
  storyCard(
    'LiftPage',
    (p, _) => LiftPage(
      heading: p.string('heading') ?? '',
      parts: p.rows('parts'),
      hints: p.rows('hints'),
      lifted: p.boolean('lifted') ?? false,
      line: p.whole('line'),
      voice: p.string('voice') ?? 'What’s happening',
      quiet: p.boolean('quiet') ?? false,
      lift: (up) {
        p.write('lifted', up);
        p.send('onLift');
      },
      step: (n) => p.write('line', n),
      speak: (name) => p.write('voice', name),
    ),
    values: ['heading', 'parts', 'hints', 'lifted', 'line', 'voice', 'quiet'],
    actions: ['onLift'],
  ),
  storyCard(
    'GuideBar',
    (p, _) => GuideBar(
      line: p.string('line') ?? '',
      speaking: p.boolean('speaking') ?? false,
      done: p.number('done') ?? 0,
      asks: p.words('asks'),
      toggle: () => p.send('onToggle'),
      ask: (text) {
        p.write('said', text);
        p.send('onAsk');
      },
    ),
    values: ['line', 'speaking', 'done', 'asks', 'said'],
    actions: ['onToggle', 'onAsk'],
  ),
];
