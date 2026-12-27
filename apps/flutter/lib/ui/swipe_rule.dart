abstract final class SwipeRule {
  static const edge = 20.0;
  static const share = 1 / 3;
  static const flick = 1.0;

  static bool goes({required double pulled, required double speed}) =>
      speed.abs() >= flick ? speed > 0 : pulled > share;
}
