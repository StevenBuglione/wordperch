enum Elsewhere { nothing, placed, changed, restarted }

typedef _Mark = ({String start, int changes, int places});
typedef _Own = ({String start, int? changes, int? places});

class ChangeMarks {
  _Mark? _read, _latest;
  final _mine = <_Own>{};
  String? _known;
  String? get known => _known;

  static _Own? _part(String text) {
    final parts = text.split('-');
    if (parts.length < 3) return null;
    final places = int.tryParse(parts.removeLast());
    final changes = int.tryParse(parts.removeLast());
    return (start: parts.join('-'), changes: changes, places: places);
  }

  static _Mark? _parse(String text) => switch (_part(text)) {
    (:final start, :final changes?, :final places?) => (
      start: start,
      changes: changes,
      places: places,
    ),
    _ => null,
  };

  Elsewhere heard(String text) {
    final mark = _parse(text);
    if (mark == null) return Elsewhere.nothing;
    final before = _latest;
    final older =
        before != null &&
        before.start == mark.start &&
        mark.changes <= before.changes &&
        mark.places <= before.places;
    if (!older) {
      _latest = mark;
      _known = text;
    }
    _read ??= mark;
    return waiting;
  }

  void made(String text) {
    final mark = _part(text);
    if (mark != null) _mine.add(mark);
  }

  bool _others(int from, int to, Iterable<int> mine) =>
      to - from > mine.where((at) => at > from && at <= to).toSet().length;

  Elsewhere get waiting {
    final read = _read, latest = _latest;
    if (read == null || latest == null || read == latest) {
      return Elsewhere.nothing;
    }
    if (read.start != latest.start) return Elsewhere.restarted;
    final mine = _mine.where((mark) => mark.start == read.start);
    final changes = [for (final mark in mine) ?mark.changes];
    final places = [for (final mark in mine) ?mark.places];
    if (_others(read.changes, latest.changes, changes)) {
      return Elsewhere.changed;
    }
    if (_others(read.places, latest.places, places)) return Elsewhere.placed;
    return Elsewhere.nothing;
  }

  void caughtUp() {
    final read = _read = _latest;
    _mine.removeWhere(
      (mark) =>
          mark.start != read?.start ||
          (mark.changes ?? 0) <= read!.changes &&
              (mark.places ?? 0) <= read.places,
    );
  }
}
