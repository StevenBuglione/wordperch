import 'package:material_ui/material_ui.dart';

import '../cards/models.dart';

T _pick<T extends Enum>(List<T> all, String name, T otherwise) =>
    all.where((v) => v.name == name).firstOrNull ?? otherwise;

enum Place {
  field,
  hills,
  garden,
  forest,
  mountain,
  river,
  shore,
  sea,
  desert,
  village,
  city,
  street,
  castle,
  cave,
  space,
  room,
  study,
  kitchen,
  hall,
  church,
  cellar,
  workshop,
  theatre,
  train,
  cabin;

  bool get inside => index >= room.index;
}

enum Hour { dawn, day, dusk, night }

enum Weather { clear, cloud, rain, storm, snow, fog, wind }

enum Mood { calm, warm, tense, sad, eerie, joyful }

enum Pose { stand, walk, sit, kneel, lie, reach, think, bow }

enum Wears { simple, suit, coat, dress, robe, apron, uniform }

enum Hair { short, long, bun, bald, hat, hood, cap, beard }

const _colors = {
  'red': Color(0xffa8383a),
  'rose': Color(0xffc7707f),
  'orange': Color(0xffcf7a3c),
  'gold': Color(0xffd0a04a),
  'cream': Color(0xffe6d7b8),
  'white': Color(0xffece8e0),
  'green': Color(0xff57805a),
  'olive': Color(0xff7d7f4a),
  'teal': Color(0xff3d7f80),
  'blue': Color(0xff4a6ea3),
  'navy': Color(0xff2f3d63),
  'purple': Color(0xff735b9a),
  'plum': Color(0xff6b3a56),
  'brown': Color(0xff7a5238),
  'grey': Color(0xff7b7f86),
  'black': Color(0xff24222a),
};

Color? colorNamed(String name) => _colors[name];

double _across(Object? at, double otherwise) => switch (at) {
  final num n => n.toDouble().clamp(-10, 110),
  'left' => 24,
  'center' => 50,
  'right' => 76,
  _ => otherwise,
};

class Actor {
  Actor(Fields f, double otherwise)
    : id = f.text('id', f.text('kind')),
      at = _across(f['at'], otherwise),
      to = _across(f['to'], _across(f['at'], otherwise)),
      far = f.text('depth') == 'far',
      near = f.text('depth') == 'near',
      enters = f.whole('enters'),
      leaves = f.whole('leaves', 999),
      moves = f.whole('moves', f.whole('enters')),
      up = f.number('up').clamp(0, 100),
      size = f.number('size', 1).clamp(.3, 3),
      left = f.text('facing') == 'left',
      on = f.text('on'),
      placed = f['at'] != null,
      color = colorNamed(f.text('color'));
  final String id, on;
  final double at, to, up, size;
  final bool far, near, left, placed;
  final int enters, leaves, moves;
  final Color? color;
}

class Figure extends Actor {
  Figure(super.f, super.otherwise)
    : pose = _pick(Pose.values, f.text('pose'), Pose.stand),
      wears = _pick(Wears.values, f.text('wears'), Wears.simple),
      hair = _pick(Hair.values, f.text('hair'), Hair.short),
      skin = f.text('skin'),
      hairColor = colorNamed(f.text('hairColor')),
      child = f.flag('child'),
      holds = f.text('holds');
  final Pose pose;
  final Wears wears;
  final Hair hair;
  final Color? hairColor;
  final String skin, holds;
  final bool child;
}

class Thing extends Actor {
  Thing(super.f, super.otherwise)
    : kind = f.text('kind'),
      shows = f.text('shows'),
      parts = [
        for (final p in f.rows('parts').take(24))
          (p.text('tone', 'a'), p.text('d')),
      ],
      tall = f.number('tall', 60).clamp(4, 260) / 100;
  final String kind, shows;
  final List<(String, String)> parts;
  final double tall;
}

class SceneSpec {
  factory SceneSpec.of(Object? value) => switch (value) {
    final Fields f => _read[f] ??= SceneSpec._(f),
    final String s => _read[s] ??= SceneSpec._({'place': s}),
    _ => _read[''] ??= SceneSpec._(const {}),
  };
  SceneSpec._(Fields f)
    : place = _pick(Place.values, f.text('place'), Place.hills),
      hour = _pick(Hour.values, f.text('hour'), Hour.dusk),
      bare = f.text('sky') == 'bare',
      weather = _pick(Weather.values, f.text('weather'), Weather.clear),
      mood = _pick(Mood.values, f.text('mood'), Mood.calm),
      color = colorNamed(f.text('color')),
      close = f.flag('close'),
      people = [
        for (final (i, p) in f.rows('people').take(7).indexed)
          Figure(p, 50 + (i.isEven ? 1 : -1) * ((i + 1) ~/ 2) * 22),
      ],
      things = [
        for (final (i, t) in f.rows('things').take(14).indexed)
          Thing(t, 18 + (i * 37) % 74),
      ],
      beats = f.rows('beats');

  static final _read = Map<Object, SceneSpec>.identity();
  final Place place;
  final Hour hour;
  final bool bare;
  final Weather weather;
  final Mood mood;
  final Color? color;
  final bool close;
  final List<Figure> people;
  final List<Thing> things;
  final List<Fields> beats;

  Actor? named(String id) => id.isEmpty
      ? null
      : [...people, ...things].where((a) => a.id == id).firstOrNull;
}
