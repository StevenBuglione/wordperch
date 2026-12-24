import 'dart:math' as math;

class Settling {
  Settling(this.value) : _aim = value;
  static const _pull = 4 * math.pi;

  double value, _aim, _speed = 0;

  set aim(double next) => _aim = next;
  bool get settled => value == _aim;

  void arrive() {
    value = _aim;
    _speed = 0;
  }

  void step(double seconds) {
    final away = value - _aim, left = math.exp(-_pull * seconds);
    final gained = (_speed + _pull * away) * seconds;
    value = _aim + (away + gained) * left;
    _speed = (_speed - _pull * gained) * left;
    if ((value - _aim).abs() < .001 && _speed.abs() < .01) arrive();
  }
}
