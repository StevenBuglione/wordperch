import 'agent.dart';

typedef Play = Future<void> Function(MockAgent agent);

class StudioScene {
  const StudioScene(
    this.id,
    this.title,
    this.about,
    this.play, {
    this.tint = 'crimson',
  });
  final String id, title, about, tint;
  final Play play;
}

class SceneGroup {
  const SceneGroup(this.name, this.scenes);
  final String name;
  final List<StudioScene> scenes;
}
