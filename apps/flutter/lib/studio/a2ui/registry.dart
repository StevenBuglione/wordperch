import 'books/books.dart';
import 'mind_scenes.dart';
import 'read_scenes.dart';
import 'scenes.dart';
import 'studio_scene.dart';
import 'world_scenes.dart';

final sceneGroups = <SceneGroup>[
  ...readScenes,
  ...worldScenes,
  ...mindScenes,
  SceneGroup('The first ten', [
    for (final MapEntry(key: id, value: (title, about))
        in Scenes.titles.entries)
      StudioScene(id, title, about, (agent) => Scenes.play(agent, id)),
  ]),
];

final studioScenes = {
  for (final group in sceneGroups)
    for (final scene in group.scenes) scene.id: scene,
  for (final book in bookPacks)
    for (final scene in book.scenes) scene.id: scene,
};
