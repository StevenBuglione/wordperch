import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'adaptive.dart';
import 'tones.dart';

@immutable
class GlassLook {
  const GlassLook._({
    required this.pale,
    this.bends = false,
    this.body = 0,
    this.gain = 1,
    this.room = 100,
    this.color = 1,
    this.rim = 0,
    this.shine = 0,
    this.shade = 0,
    this.hairline = 0,
    this.bend = 34,
    this.softness = 6.5,
    this.blur = 14,
    this.line = Colors.white,
    this.edge = const [.45, .06, .22, .05, .28],
    this.shadows = _wideShadow,
    this.fill,
    this.tint,
  });

  final bool pale, bends;
  final double body, gain, room, color, rim, shine, shade;
  final double hairline, bend, softness, blur;
  final Color line;
  final List<double> edge;
  final List<BoxShadow> shadows;
  final Color? fill;
  final List<Color>? tint;

  static const band = 13.0;
  static const rimWidth = 1.0;
  static const shadeDrop = 8.0;
  static const shadeSpread = 14.0;

  static const _wideShadow = [
    BoxShadow(color: Color(0x30000000), blurRadius: 18, offset: Offset(0, 5)),
  ];
  static const _phoneShadow = [
    BoxShadow(color: Color(0x24000000), blurRadius: 24, offset: Offset(0, 8)),
  ];

  static const _dayShadow = [
    BoxShadow(color: Color(0x2b000000), blurRadius: 24, offset: Offset(0, 8)),
    BoxShadow(color: Color(0x30000000), blurRadius: 1.2),
  ];

  static const night = GlassLook._(
    pale: false,
    bends: true,
    body: .098,
    gain: .44,
    room: .13,
    color: .92,
    rim: .95,
    shade: .14,
    blur: 9,
    edge: [.30, .12, .06, .12, .24],
    shadows: _phoneShadow,
  );
  static const day = GlassLook._(
    pale: true,
    bends: true,
    body: .012,
    gain: .29,
    color: .46,
    rim: .02,
    shine: .05,
    shade: .17,
    hairline: .13,
    blur: 9,
    edge: [.9, .5, .3, .5, .8],
    shadows: _dayShadow,
  );
  static const nightLens = GlassLook._(
    pale: false,
    bends: true,
    body: .06,
    gain: .96,
    rim: .7,
    shine: .16,
    shade: .16,
    bend: 9,
    softness: .4,
  );
  static const dayLens = GlassLook._(
    pale: false,
    bends: true,
    gain: .97,
    rim: .04,
    shine: .05,
    shade: .16,
    bend: 9,
    softness: .4,
  );
  static const _wideNight = GlassLook._(
    pale: false,
    body: .102,
    gain: .34,
    color: .46,
    blur: 14,
  );
  static const _wideDark = GlassLook._(
    pale: false,
    blur: 15,
    tint: [Color(0x9228282b), Color(0x991b1b1e)],
  );
  static const _wideDay = GlassLook._(
    pale: true,
    blur: 15,
    line: Colors.black,
    edge: [.18, .06, .22, .05, .28],
    tint: [Color(0xeafffefb), Color(0xdde7e5df)],
  );

  factory GlassLook._solid(Tones tone) => GlassLook._(
    pale: tone == Tones.paper,
    line: tone.ink,
    edge: tone == Tones.contrast ? const [.85, .85] : const [.65, .65],
    fill: tone.raised,
  );

  static bool clear(BuildContext context) =>
      !AccessScope.opaque(context) &&
      Tones.of(context) != Tones.contrast &&
      !MediaQuery.highContrastOf(context);

  static GlassLook of(BuildContext context) {
    final tone = Tones.of(context);
    if (!clear(context)) return GlassLook._solid(tone);
    final phone = displayOf(context).mobile;
    return switch (tone) {
      Tones.paper => phone ? day : _wideDay,
      Tones.phoneDark => phone ? night : _wideNight,
      _ => phone ? night : _wideDark,
    };
  }

  static GlassLook? lens(BuildContext context) =>
      !clear(context) || !ui.ImageFilter.isShaderFilterSupported
      ? null
      : Tones.of(context) == Tones.paper
      ? dayLens
      : nightLens;

  Rect reach(Rect shapes) {
    const spread = shadeSpread * 1.6 + 1;
    return Rect.fromLTRB(
      shapes.left - spread,
      shapes.top - spread + shadeDrop,
      shapes.right + spread,
      shapes.bottom + spread + shadeDrop,
    );
  }

  ui.ImageFilter frost() {
    final soft = ui.ImageFilter.blur(
      sigmaX: blur,
      sigmaY: blur,
      tileMode: TileMode.clamp,
    );
    if (tint != null) return soft;
    const usual = .65;
    final reach = room * (1 - math.exp(-gain * usual / room)) / usual;
    final color = pale ? math.min(.38, this.color) : this.color * reach / gain;
    final mix = reach - color;
    final r = .2126 * mix, g = .7152 * mix, b = .0722 * mix;
    final floor = 255 * (pale ? 1 - reach - body : body);
    return ui.ImageFilter.compose(
      inner: soft,
      outer: ColorFilter.matrix([
        for (final row in [
          [color + r, g, b],
          [r, color + g, b],
          [r, g, color + b],
        ]) ...[...row, 0, floor],
        0,
        0,
        0,
        1,
        0,
      ]),
    );
  }

  @override
  bool operator ==(Object other) =>
      other is GlassLook &&
      other.pale == pale &&
      other.bends == bends &&
      other.body == body &&
      other.gain == gain &&
      other.softness == softness &&
      other.blur == blur &&
      other.fill == fill &&
      other.line == line &&
      listEquals(other.edge, edge) &&
      listEquals(other.tint, tint);

  @override
  int get hashCode =>
      Object.hash(pale, bends, body, gain, softness, blur, fill, line);
}
