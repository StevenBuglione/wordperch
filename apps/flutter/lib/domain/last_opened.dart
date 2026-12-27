enum FilmStop { early, midway, finished }

const _started = 60000, _finished = 95;

FilmStop filmStop(int at, int? length) {
  if (length == null || length <= 0) {
    return at < _started ? FilmStop.early : FilmStop.midway;
  }
  if (at * 100 >= length * _finished) return FilmStop.finished;
  final begins = length ~/ 50 < _started ? length ~/ 50 : _started;
  return at < begins ? FilmStop.early : FilmStop.midway;
}

bool filmIsLast({required int? film, int? book, int? aside}) =>
    film != null && film > (book ?? 0) && film > (aside ?? 0);
