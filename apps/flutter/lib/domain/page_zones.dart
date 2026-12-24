enum PageZone {
  next,
  previous,
  middle;

  static const _back = .25, _ahead = .6;

  static PageZone at(double share, {required bool mirrored}) {
    final place = mirrored ? 1 - share : share;
    return place >= _ahead
        ? next
        : place < _back
        ? previous
        : middle;
  }
}
