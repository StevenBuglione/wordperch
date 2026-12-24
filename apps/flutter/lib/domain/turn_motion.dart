abstract final class TurnMotion {
  static const _flick = 260.0, _caught = .02, _resistance = .22;

  static int settle(
    double at, {
    required double pull,
    required double speed,
    required double caught,
    required bool ahead,
    required bool behind,
  }) {
    final wanted = speed.abs() > _flick
        ? speed > 0
              ? at < 0 && caught > -_caught
                    ? 0
                    : 1
              : at > 0 && caught < _caught
              ? 0
              : -1
        : pull > .5
        ? 1
        : pull < -.5
        ? -1
        : 0;
    if (wanted > 0 && !ahead || wanted < 0 && !behind) return 0;
    return wanted;
  }

  static double follow(
    double at,
    double by, {
    required bool ahead,
    required bool behind,
  }) {
    final next = at + by;
    final loose = next > 0 && !ahead || next < 0 && !behind;
    if (!loose) return next.clamp(-1.0, 1.0);
    final from = at * next < 0 ? 0.0 : at;
    return (from + (next - from) * _resistance).clamp(-.12, .12);
  }
}
