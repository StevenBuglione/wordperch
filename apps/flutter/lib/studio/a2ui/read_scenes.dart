import 'agent.dart';
import 'dracula.dart';
import 'evening_scene.dart';
import 'guide_scene.dart';
import 'read_data.dart';
import 'scenes.dart';
import 'studio_scene.dart';
import 'touch_scenes.dart';

final readScenes = <SceneGroup>[
  const SceneGroup('Start here', [
    StudioScene(
      'evening',
      'One evening with a book',
      'Open it, fly over it, land, wonder, close it',
      playEvening,
    ),
  ]),
  const SceneGroup('While you read', [
    StudioScene(
      'landscape',
      'The book as a landscape',
      'Fly over it, follow a thread, land on a page',
      _landscape,
    ),
    StudioScene(
      'lift',
      'Lift a passage',
      'The scene builds itself, line by line',
      _lift,
    ),
    StudioScene(
      'guide',
      'The guide who points',
      'A voice that moves the page as it talks',
      playGuide,
    ),
  ]),
  instrumentScenes,
  edgeScenes,
  farScenes,
];

List<Map<String, Object?>> landChapters() => [
  for (final (i, size) in landSizes.indexed)
    {
      'size': size,
      'name': draculaNames.elementAtOrNull(i) ?? '',
      'note': landNotes.elementAtOrNull(i) ?? '',
    },
];

Message landPart({bool quiet = false}) => part('land', 'Landscape', {
  'title': 'Dracula',
  'chapters': landChapters(),
  'lights': landLights,
  'threads': landThreads,
  'place': draculaPlace,
  'chapter': at('/chapter'),
  'thread': at('/thread'),
  'quiet': quiet,
  if (!quiet) 'onRead': event('open', {'scene': 'lift'}),
});

Message liftPart({bool quiet = false}) => part('page', 'LiftPage', {
  'heading': 'No reflection',
  'parts': mirrorPage,
  'hints': mirrorHints,
  'lifted': at('/lifted'),
  'line': at('/line'),
  'voice': at('/voice'),
  'quiet': quiet,
  'onLift': event('lift', {'lifted': at('/lifted')}),
});

const pageState = <String, Object?>{
  'lifted': false,
  'line': 0,
  'voice': 'What’s happening',
};

Future<void> _landscape(MockAgent agent) async => agent.open(
  Scenes.page,
  [
    {...landPart(), 'id': 'root'},
  ],
  {'chapter': 0, 'thread': ''},
);

Future<void> _lift(MockAgent agent) async => agent.open(Scenes.page, [
  {...liftPart(), 'id': 'root'},
], pageState);
