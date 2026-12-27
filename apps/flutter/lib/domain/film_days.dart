typedef SeenFilm<T> = ({T card, String work, DateTime at});

List<(DateTime, List<SeenFilm<T>>)> filmDays<T>(Iterable<SeenFilm<T>> seen) {
  final days = <(DateTime, List<SeenFilm<T>>)>[];
  for (final one in seen) {
    final day = DateTime(one.at.year, one.at.month, one.at.day);
    if (days.lastOrNull?.$1 != day) days.add((day, []));
    final films = days.last.$2;
    if (films.every((other) => other.work != one.work)) films.add(one);
  }
  return days;
}
