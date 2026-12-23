import 'dart:math' as math;
import 'dart:ui';

class Agent {
  Agent(this.at, this.way, this.trait);
  Offset at;
  double way, trait, shown = 1, target = 1;
  bool second = false;
}

abstract class Engine {
  Engine(this.dials);
  factory Engine.of(String kind, List<double> dials) => switch (kind) {
    'spread' => Spread(dials),
    'balance' => Balance(dials),
    'grow' => Grow(dials),
    'flow' => Flow(dials),
    _ => Select(dials),
  };

  final List<double> dials;
  final random = math.Random();
  final agents = <Agent>[];

  double dial(int i, double otherwise) =>
      i < dials.length ? dials[i] : otherwise;
  double get value;
  void act() {}
  void step();

  Agent add(double trait, [Offset? near]) {
    final a = Agent(
      near == null
          ? Offset(random.nextDouble(), random.nextDouble())
          : Offset(
              (near.dx + (random.nextDouble() - .5) * .6).clamp(.05, .95),
              (near.dy + (random.nextDouble() - .5) * .6).clamp(.06, .94),
            ),
      random.nextDouble() * 6.3,
      trait.clamp(0, 1),
    )..shown = 0;
    agents.add(a);
    return a;
  }

  void move(double dt) {
    for (final a in agents) {
      a
        ..way += (random.nextDouble() - .5) * 5 * dt
        ..shown += (a.target - a.shown).clamp(-dt * 2.6, dt * 2.6);
      final next = a.at + Offset.fromDirection(a.way, .035 * dt);
      if (next.dx < .04 || next.dx > .96 || next.dy < .05 || next.dy > .95) {
        a.way += math.pi;
      } else {
        a.at = next;
      }
    }
    agents.removeWhere((a) => a.target == 0 && a.shown <= .01);
  }

  void keep(int many, bool second, double trait) {
    final now = agents
        .where((a) => a.second == second && a.target > 0)
        .toList();
    for (var i = now.length; i < many; i++) {
      add(trait).second = second;
    }
    for (var i = many; i < now.length; i++) {
      now[i].target = 0;
    }
  }
}

class Select extends Engine {
  Select(super.dials) {
    for (var i = 0; i < herd; i++) {
      add(.2 + (random.nextDouble() - .5) * (.08 + dial(1, .5) * .42));
    }
  }
  static const herd = 46;

  @override
  double get value {
    final live = agents.where((a) => a.target > 0);
    return live.isEmpty
        ? 0
        : live.fold(0.0, (sum, a) => sum + a.trait) / live.length;
  }

  @override
  void act() {
    final risk = [
      for (final a in agents)
        ((a.trait - dial(0, .8)).abs() + random.nextDouble() * .2, a),
    ]..sort((a, b) => b.$1.compareTo(a.$1));
    for (final (_, a) in risk.take(herd * 2 ~/ 5)) {
      a.target = 0;
    }
  }

  @override
  void step() {
    final parents = agents.where((a) => a.target > 0).toList();
    if (parents.isEmpty) return;
    for (var i = parents.length; i < herd; i++) {
      final p = parents[random.nextInt(parents.length)];
      add(p.trait + (random.nextDouble() - .5) * dial(1, .5) * .42, p.at);
    }
  }
}

class Spread extends Engine {
  Spread(super.dials) {
    for (var i = 0; i < herd; i++) {
      add(i == 0 ? 1 : 0);
    }
    wary = {
      for (final a in agents.skip(1))
        if (random.nextDouble() < dial(1, .3) * .8) a,
    };
  }
  static const herd = 48;
  late final Set<Agent> wary;

  @override
  double get value => agents.where((a) => a.trait > .5).length / herd;

  @override
  void step() {
    final told = agents.where((a) => a.trait > .5).toList();
    for (final a in agents) {
      if (a.trait > .5 || wary.contains(a)) continue;
      final close = told.where((t) => (t.at - a.at).distance < .3).length;
      if (random.nextDouble() < 1 - math.pow(1 - dial(0, .5) * .5, close)) {
        a.trait = 1;
      }
    }
  }
}

class Balance extends Engine {
  Balance(super.dials) {
    _show();
  }
  double prey = .6, hunters = .25;

  @override
  double get value => prey;

  void _show() {
    keep((prey * 48).round(), false, 0);
    keep((hunters * 26).round(), true, 1);
  }

  @override
  void step() {
    for (var i = 0; i < 6; i++) {
      final born = (.1 + dial(0, .5) * .5) * prey * (1 - prey);
      final lost = (.2 + dial(1, .5)) * prey * hunters;
      prey = (prey + (born - lost) * .4).clamp(0, 1);
      hunters = (hunters + (lost * .8 - .16 * hunters) * .4).clamp(0, 1);
    }
    _show();
  }
}

class Grow extends Engine {
  Grow(super.dials) {
    amount = 1 + dial(1, .2) * 7;
    keep(amount.round(), false, .5);
  }
  late double amount;

  @override
  double get value => (amount / 64).clamp(0, 1);

  @override
  void step() {
    amount = math.min(64, amount * (1 + dial(0, .5) * .8));
    keep(amount.round(), false, .5);
  }
}

class Flow extends Engine {
  Flow(super.dials) {
    keep((level * 56).round(), false, .5);
  }
  double level = .5;

  @override
  double get value => level;

  @override
  void step() {
    level = (level + (dial(0, .5) - dial(1, .5) * (.4 + level)) * .2).clamp(
      0,
      1,
    );
    keep((level * 56).round(), false, .5);
  }
}
