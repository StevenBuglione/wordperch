import 'dart:async';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/scheduler.dart';
import 'package:flutter/widgets.dart';

import '../domain/glass_tone.dart';
import '../domain/top_veil.dart';

abstract class Ground {
  const Ground();
  double? lightAt(Offset spot);
  double? greyAt(Offset spot);
}

double _grey(Color color) => greyOf(color.r, color.g, color.b);

class PlainGround extends Ground {
  const PlainGround(this.light, {double? grey})
    : grey = grey ?? light,
      color = null;
  PlainGround.of(Color this.color)
    : light = color.computeLuminance(),
      grey = _grey(color);
  final double light, grey;
  final Color? color;

  @override
  double lightAt(Offset spot) => light;

  @override
  double greyAt(Offset spot) => grey;

  @override
  bool operator ==(Object other) =>
      other is PlainGround &&
      other.light == light &&
      other.grey == grey &&
      other.color == color;

  @override
  int get hashCode => Object.hash(light, grey, color);
}

class Veil extends Ground {
  const Veil({
    required this.until,
    required this.tone,
    required this.strength,
    required this.page,
    required this.paleness,
  });
  final double until, strength, page, paleness;
  final TopVeil tone;

  @override
  double? lightAt(Offset spot) =>
      strength > .5 && spot.dy < until + TopVeil.bar ? paleness : null;

  @override
  double? greyAt(Offset spot) => null;

  double over(double grey, Offset spot) => tone.over(
    grey,
    page: page,
    share: strength * TopVeil.share(spot.dy - until),
  );
}

class PictureGround extends Ground {
  const PictureGround(this.picture, this.edition, this.size);
  final ImageProvider picture;
  final Object edition;
  final Size size;

  static const across = 6, down = 9;
  static final _known = Expando<List<Color>>();
  static final _asked = Expando<bool>();

  @override
  double? lightAt(Offset spot) => _at(spot)?.computeLuminance();

  @override
  double? greyAt(Offset spot) => switch (_at(spot)) {
    final color? => _grey(color),
    _ => null,
  };

  Color? _at(Offset spot) {
    final cells = _known[edition];
    if (cells == null) {
      _ask();
      return null;
    }
    int cell(double part, int count) =>
        (part * count).floor().clamp(0, count - 1);
    final row = cell(spot.dy / size.height, down);
    return cells[row * across + cell(spot.dx / size.width, across)];
  }

  void _ask() {
    if (_asked[edition] ?? false) return;
    _asked[edition] = true;
    final stream = picture.resolve(ImageConfiguration.empty);
    late final ImageStreamListener listener;
    listener = ImageStreamListener((info, _) {
      stream.removeListener(listener);
      unawaited(_look(info));
    }, onError: (_, _) => stream.removeListener(listener));
    stream.addListener(listener);
  }

  Future<void> _look(ImageInfo info) async {
    final source = info.image;
    final recorder = ui.PictureRecorder();
    Canvas(recorder).drawImageRect(
      source,
      Rect.fromLTWH(0, 0, source.width.toDouble(), source.height.toDouble()),
      Rect.fromLTWH(0, 0, across.toDouble(), down.toDouble()),
      Paint()..filterQuality = FilterQuality.medium,
    );
    final drawn = recorder.endRecording();
    ui.Image? small;
    try {
      small = await drawn.toImage(across, down);
      final pixels = await small.toByteData(
        format: ui.ImageByteFormat.rawStraightRgba,
      );
      if (pixels == null) return;
      _known[edition] = colorsOf(pixels);
      SchedulerBinding.instance.scheduleFrame();
    } on Exception {
      return;
    } finally {
      small?.dispose();
      drawn.dispose();
      info.dispose();
    }
  }

  static List<Color> colorsOf(ByteData rgba) => [
    for (var i = 0; i + 3 < rgba.lengthInBytes; i += 4)
      Color.fromARGB(
        255,
        rgba.getUint8(i),
        rgba.getUint8(i + 1),
        rgba.getUint8(i + 2),
      ),
  ];

  @override
  bool operator ==(Object other) =>
      other is PictureGround && other.edition == edition && other.size == size;

  @override
  int get hashCode => Object.hash(edition, size);
}

class Grounded extends StatelessWidget {
  const Grounded(this.ground, {required this.child, super.key});
  final Ground ground;
  final Widget child;

  @override
  Widget build(BuildContext context) =>
      AnnotatedRegion<Ground>(value: ground, child: child);
}

class ToneGround extends StatelessWidget {
  const ToneGround(this.color, {this.child, super.key});
  final Color color;
  final Widget? child;

  @override
  Widget build(BuildContext context) => Grounded(
    PlainGround.of(color),
    child: ColoredBox(color: color, child: child),
  );
}

Brightness clockInk(Iterable<double> lights, Brightness resting) {
  int reads(double ink) => lights.where((light) {
    final (high, low) = light > ink ? (light, ink) : (ink, light);
    return (high + .05) / (low + .05) >= 3;
  }).length;
  final white = reads(1), black = reads(0);
  if (white == black) return resting;
  final better = white > black ? Brightness.light : Brightness.dark;
  final kept = resting == Brightness.light ? white : black;
  return kept == lights.length ? resting : better;
}
