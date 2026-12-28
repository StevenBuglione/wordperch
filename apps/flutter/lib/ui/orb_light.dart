import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

typedef OrbPose = ({
  double drift,
  double core,
  double rim,
  double spin,
  double gather,
  double life,
});

typedef OrbColors = ({Color first, Color second});

OrbColors blendOrb(OrbColors from, OrbColors to, double at) => (
  first: _throughHues(from.first, to.first, at),
  second: _throughHues(from.second, to.second, at),
);

Color _throughHues(Color from, Color to, double at) {
  final a = HSLColor.fromColor(from), b = HSLColor.fromColor(to);
  final turn = (b.hue - a.hue + 540) % 360 - 180;
  double part(double from, double to) => from + (to - from) * at;
  return HSLColor.fromAHSL(
    1,
    (a.hue + turn * at) % 360,
    part(a.saturation, b.saturation).clamp(0, 1),
    part(a.lightness, b.lightness).clamp(0, 1),
  ).toColor();
}

typedef OrbTint = ({Color first, Color second, bool paper});

class OrbLight {
  OrbLight(ui.FragmentProgram program) : _shader = program.fragmentShader();
  final ui.FragmentShader _shader;
  static const margin = 1.7, plainest = 64.0;
  static final program = ValueNotifier<ui.FragmentProgram?>(null);
  static bool _asked = false;

  @visibleForTesting
  static VoidCallback? leftToPictures;

  static void prepare() {
    if (_asked) return;
    _asked = true;
    unawaited(_load());
  }

  static Future<void> _load() async {
    try {
      program.value = await ui.FragmentProgram.fromAsset('shaders/orb.frag');
    } on Object catch (error) {
      debugPrint('Orb light unavailable. Using a plain gradient. $error');
    }
  }

  void paint(
    Canvas canvas,
    Offset center,
    double radius,
    double ratio,
    OrbPose pose,
    OrbTint tint,
    double size,
  ) {
    final reach = radius * margin;
    final wide = (reach * 2 * density(size, ratio)).ceilToDouble();
    if (wide < 1) return;
    final values = [
      wide,
      wide,
      pose.drift,
      pose.core,
      pose.rim,
      pose.spin,
      pose.gather,
      pose.life,
      if (tint.paper) 1.0 else 0.0,
      tint.first.r,
      tint.first.g,
      tint.first.b,
      tint.second.r,
      tint.second.g,
      tint.second.b,
      (plainest / size - 1).clamp(0.0, 1.0),
    ];
    for (final (i, value) in values.indexed) {
      _shader.setFloat(i, value);
    }
    final whole = Offset.zero & Size.square(wide);
    final place = Rect.fromCircle(center: center, radius: reach);
    if (kIsWeb) {
      canvas
        ..save()
        ..translate(place.left, place.top)
        ..scale(place.width / wide)
        ..drawRect(whole, Paint()..shader = _shader)
        ..restore();
      return;
    }
    final recorder = ui.PictureRecorder();
    Canvas(recorder).drawRect(whole, Paint()..shader = _shader);
    final picture = recorder.endRecording();
    if (leftToPictures case final leave?) {
      leave();
      canvas
        ..save()
        ..translate(place.left, place.top)
        ..scale(place.width / wide)
        ..drawPicture(picture)
        ..restore();
      picture.dispose();
      return;
    }
    final drawn = picture.toImageSync(wide.toInt(), wide.toInt());
    picture.dispose();
    canvas.drawImageRect(
      drawn,
      whole,
      place,
      Paint()..filterQuality = FilterQuality.low,
    );
    drawn.dispose();
  }

  static double density(double size, double ratio) => kIsWeb
      ? ratio
      : math.min(ratio, 2 - .5 * ((size - 52) / 68).clamp(0.0, 1.0));

  static void plain(
    Canvas canvas,
    Offset center,
    double radius,
    OrbPose pose,
    OrbTint tint,
  ) {
    const grey = Color(0xff5b5b63);
    final first = Color.lerp(grey, tint.first, pose.life)!;
    final second = Color.lerp(grey, tint.second, pose.life)!;
    canvas.drawCircle(
      center,
      radius,
      Paint()
        ..shader = ui.Gradient.radial(
          center.translate(0, radius * .3),
          radius * 1.3,
          [
            Color.lerp(first, const Color(0xffffffff), .3 + .4 * pose.core)!,
            first,
            second,
          ],
          const [0, .45, 1],
        ),
    );
  }

  void dispose() => _shader.dispose();
}
