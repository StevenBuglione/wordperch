import 'package:a2ui_core/a2ui_core.dart';
import 'package:a2ui_flutter/a2ui_flutter.dart';
import 'package:material_ui/material_ui.dart';

import '../cards/constellation.dart';
import '../cards/journey.dart';
import '../cards/models.dart';
import '../cards/page.dart';
import '../cards/scrubber.dart';
import '../cards/shell.dart';
import '../cards/tide.dart';
import '../typography.dart';
import 'catalog_mind.dart';
import 'catalog_pages.dart';
import 'catalog_read.dart';
import 'catalog_shared.dart';
import 'catalog_touch.dart';
import 'catalog_world.dart';
import 'story_card.dart';

export 'story_card.dart' show storyCatalogId;

final storyCatalog = CatalogImplementation(
  id: storyCatalogId,
  protocolVersion: A2uiProtocolVersion.v1_0,
  components: [
    ...pageCards,
    ...sharedCards,
    ...readCards,
    ...touchCards,
    ...worldCards,
    ...mindCards,
    storyCard(
      'Page',
      (p, children) => StoryPage(
        cover: p.string('cover'),
        dock: children('dock'),
        children: children('children'),
      ),
      values: ['cover'],
      children: ['children', 'dock'],
    ),
    storyCard(
      'BookHeader',
      (p, _) => BookHeader(
        p.string('title') ?? '',
        p.string('detail') ?? '',
        p.string('cover') ?? '',
      ),
      values: ['title', 'detail', 'cover'],
    ),
    storyCard(
      'Stack',
      (p, children) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        spacing: p.number('gap') ?? 14,
        children: children('children'),
      ),
      values: ['gap'],
      children: ['children'],
    ),
    storyCard(
      'Heading',
      (p, _) => Padding(
        padding: const EdgeInsets.fromLTRB(6, 14, 6, 0),
        child: Text(
          p.string('text') ?? '',
          style: type(
            24,
            weight: FontWeight.w700,
            color: cardInk,
            tracking: -.6,
            height: 1.15,
          ),
        ),
      ),
      values: ['text'],
    ),
    storyCard(
      'Prose',
      (p, _) => Padding(
        padding: const EdgeInsets.symmetric(horizontal: 6),
        child: Text(
          p.string('text') ?? '',
          style: type(17, color: const Color(0xffe9e6e9), height: 1.42),
        ),
      ),
      values: ['text'],
    ),
    storyCard(
      'Constellation',
      (p, _) => Constellation(
        title: p.string('title') ?? 'Who’s connected',
        people: [for (final f in p.rows('people')) Person(f)],
        bonds: [for (final f in p.rows('bonds')) Bond(f)],
        chapter: p.whole('chapter', 1),
        focus: p.string('focus'),
        choose: (id) => p.write('focus', id),
      ),
      values: ['title', 'people', 'bonds', 'chapter', 'focus'],
    ),
    storyCard(
      'Journey',
      (p, _) => Journey(
        title: p.string('title') ?? 'Where the story is',
        stops: [for (final f in p.rows('stops')) Stop(f)],
        chapter: p.whole('chapter', 1),
        linked: p.boolean('linked') ?? true,
      ),
      values: ['title', 'stops', 'chapter', 'linked'],
    ),
    storyCard(
      'Tide',
      (p, _) => Tide(
        title: p.string('title') ?? 'The tension so far',
        beats: [for (final f in p.rows('beats')) Beat(f)],
        chapter: p.whole('chapter', 1),
        place: p.whole('place', 1),
        move: (n) => p.write('chapter', n),
        low: p.string('low') ?? 'Calm',
        high: p.string('high') ?? 'Dread',
      ),
      values: ['title', 'beats', 'chapter', 'place', 'low', 'high'],
    ),
    storyCard(
      'ChapterScrubber',
      (p, _) => ChapterScrubber(
        chapter: p.whole('chapter', 1),
        place: p.whole('place', 1),
        total: p.whole('total', 1),
        names: p.words('names'),
        move: (n) => p.write('chapter', n),
      ),
      values: ['chapter', 'place', 'total', 'names'],
    ),
  ],
);
