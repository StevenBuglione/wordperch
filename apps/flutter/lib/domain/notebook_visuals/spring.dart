import 'dart:math' as math;

class Spring {
  Spring(this.value, {this.pace = 11, this.damping = 1}) : goal = value;
  double value, goal, speed = 0, wait = 0;
  final double pace, damping;

  bool get resting => value == goal && speed == 0;

  void rest([double? at]) {
    goal = at ?? goal;
    value = goal;
    speed = 0;
    wait = 0;
  }

  void step(double seconds) {
    if (resting || seconds <= 0) return;
    if (wait > 0) {
      wait -= seconds;
      return;
    }
    final off = value - goal;
    if (damping >= 1) {
      final pull = speed + pace * off;
      final fade = math.exp(-pace * seconds);
      value = goal + (off + pull * seconds) * fade;
      speed = (speed - pace * pull * seconds) * fade;
    } else {
      final slow = damping * pace;
      final turn = pace * math.sqrt(1 - damping * damping);
      final swing = (speed + slow * off) / turn;
      final fade = math.exp(-slow * seconds);
      final c = math.cos(turn * seconds), s = math.sin(turn * seconds);
      value = goal + fade * (off * c + swing * s);
      speed =
          fade *
          ((swing * turn - slow * off) * c - (off * turn + slow * swing) * s);
    }
    if ((value - goal).abs() < .0015 && speed.abs() < .02) rest();
  }
}
