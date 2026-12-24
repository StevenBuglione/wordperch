const _worthHiding = 3, _filling = 4;

int chaptersTuckedAway({
  required int current,
  required int count,
  required bool finished,
}) {
  if (finished || current < 0) return 0;
  final room = count - _filling;
  final tucked = current < room ? current : room;
  return tucked < _worthHiding ? 0 : tucked;
}
