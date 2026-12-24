import 'dart:math' as math;
import 'dart:ui' show Color;

import '../../data/voice_agents.dart';
import '../../ui/orb_light.dart';

const voicePalette = <OrbColors>[
  (first: Color(0xffc2ac61), second: Color(0xff40b4b3)),
  (first: Color(0xffe76a9c), second: Color(0xff7e45d3)),
  (first: Color(0xffebcf47), second: Color(0xffda541b)),
  (first: Color(0xff6cd1e5), second: Color(0xff215ade)),
  (first: Color(0xfff0a266), second: Color(0xffc43198)),
  (first: Color(0xffb0db4d), second: Color(0xff389f45)),
  (first: Color(0xffef8261), second: Color(0xffc7233f)),
  (first: Color(0xff68d4ad), second: Color(0xff423ecc)),
  (first: Color(0xffe0527c), second: Color(0xffd38e17)),
  (first: Color(0xffb191e8), second: Color(0xff219fde)),
  (first: Color(0xff71b9ea), second: Color(0xff8c2d9f)),
  (first: Color(0xff5fb1e7), second: Color(0xff21a16e)),
  (first: Color(0xffaa94e6), second: Color(0xffd25683)),
  (first: Color(0xff5ccc94), second: Color(0xff94a121)),
  (first: Color(0xffee7e68), second: Color(0xff3589e9)),
  (first: Color(0xffe788a8), second: Color(0xffb6622b)),
  (first: Color(0xffe77eb6), second: Color(0xff22afbf)),
  (first: Color(0xff50cfe2), second: Color(0xff902bd4)),
  (first: Color(0xfff78045), second: Color(0xffc430cf)),
  (first: Color(0xfff3945e), second: Color(0xffe1b114)),
  (first: Color(0xffed9345), second: Color(0xff33a389)),
  (first: Color(0xff66b1ea), second: Color(0xffc95ec2)),
  (first: Color(0xffe580e5), second: Color(0xff1f32e0)),
  (first: Color(0xff6ecfb1), second: Color(0xffde6f54)),
  (first: Color(0xffa8d3f0), second: Color(0xffdb8089)),
  (first: Color(0xfff1a7cc), second: Color(0xff8093d0)),
  (first: Color(0xffd583e2), second: Color(0xff9e1a65)),
  (first: Color(0xffad7be0), second: Color(0xff91b62b)),
];

const _familiar = 'marin', _apart = .16;
const _large = 1000003;

final _seen = Expando<Map<String, OrbColors>>();

OrbColors voiceColors(VoiceAgentInfo? agent, String? voice) {
  if (agent == null || voice == null) return voicePalette.first;
  final given = _seen[agent] ??= giveColors([
    for (final each in agent.voices) each.id,
  ]);
  return given[voice] ?? giveColors([voice])[voice]!;
}

Map<String, OrbColors> giveColors(Iterable<String> voices) {
  final count = voicePalette.length;
  final ids = voices.toSet();
  final kept = ids.any(_isFamiliar);
  final given = <String, OrbColors>{};
  final free = <int>{};
  OrbColors? last;
  var round = -1;
  for (final id in ids) {
    if (_isFamiliar(id)) {
      last = given[id] = voicePalette.first;
      continue;
    }
    if (free.isEmpty) {
      round++;
      free.addAll([for (var i = kept && round == 0 ? 1 : 0; i < count; i++) i]);
    }
    final start = _number(id) % count;
    final slots = [
      for (var step = 0; step < count; step++)
        if (free.contains((start + step) % count)) (start + step) % count,
    ];
    OrbColors pair(int slot) => _pair(slot, round);
    double gap(int slot) => last == null ? 1 : colorsApart(pair(slot), last);
    final slot =
        slots.where((slot) => gap(slot) >= _apart).firstOrNull ??
        slots.reduce((a, b) => gap(b) > gap(a) ? b : a);
    free.remove(slot);
    last = given[id] = pair(slot);
  }
  return given;
}

bool _isFamiliar(String id) => id.toLowerCase() == _familiar;

OrbColors _pair(int slot, int round) => (
  first: voicePalette[(slot + round * 5) % voicePalette.length].first,
  second: voicePalette[slot].second,
);

int _number(String id) => id.toLowerCase().codeUnits.fold(
  7,
  (number, unit) => (number * 131 + unit) % _large,
);

double colorsApart(OrbColors a, OrbColors b) =>
    .7 * _distance(a.second, b.second) + .3 * _distance(a.first, b.first);

double _distance(Color a, Color b) {
  final (al, aa, ab) = _lab(a);
  final (bl, ba, bb) = _lab(b);
  return math.sqrt(
    math.pow(al - bl, 2) + math.pow(aa - ba, 2) + math.pow(ab - bb, 2),
  );
}

(double, double, double) _lab(Color color) {
  double linear(double v) =>
      v <= .04045 ? v / 12.92 : math.pow((v + .055) / 1.055, 2.4).toDouble();
  double root(double v) => math.pow(v, 1 / 3).toDouble();
  final r = linear(color.r), g = linear(color.g), b = linear(color.b);
  final l = root(.4122214708 * r + .5363325363 * g + .0514459929 * b);
  final m = root(.2119034982 * r + .6806995451 * g + .1073969566 * b);
  final s = root(.0883024619 * r + .2817188376 * g + .6299787005 * b);
  return (
    .2104542553 * l + .793617785 * m - .0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + .4505937099 * s,
    .0259040371 * l + .7827717662 * m - .808675766 * s,
  );
}
