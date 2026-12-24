import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../domain/glass_tone.dart';
import 'access_scope.dart';
import 'adaptive.dart';
import 'glass_layer.dart' show GlassBend;
import 'tones.dart';

enum PhoneGlass { clear, contrasted, solid, nightLens, dayLens }

@immutable
class GlassLook {
  const GlassLook._({
    required this.pale,
    this.phone,
    this.body = 0,
    this.gain = 1,
    this.color = 1,
    this.blur = 14,
    this.line = Colors.white,
    this.edge = const [.45, .06, .22, .05, .28],
    this.fill,
    this.tint,
  });

  final bool pale;
  final PhoneGlass? phone;
  final double body, gain, color, blur;
  final Color line;
  final List<double> edge;
  final Color? fill;
  final List<Color>? tint;

  static const room = 100.0;
  static const shadows = [
    BoxShadow(color: Color(0x30000000), blurRadius: 18, offset: Offset(0, 5)),
  ];
  static const night = GlassLook._(pale: false, phone: PhoneGlass.clear);
  static const day = GlassLook._(pale: true, phone: PhoneGlass.clear);
  static const _nightContrast = GlassLook._(
    pale: false,
    phone: PhoneGlass.contrasted,
  );
  static const _dayContrast = GlassLook._(
    pale: true,
    phone: PhoneGlass.contrasted,
  );
  static const _nightSolid = GlassLook._(pale: false, phone: PhoneGlass.solid);
  static const _daySolid = GlassLook._(pale: true, phone: PhoneGlass.solid);
  static const nightLens = GlassLook._(
    pale: false,
    phone: PhoneGlass.nightLens,
  );
  static const dayLens = GlassLook._(pale: true, phone: PhoneGlass.dayLens);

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
    if (displayOf(context).mobile) {
      final pale = tone == Tones.paper;
      if (AccessScope.opaque(context)) return pale ? _daySolid : _nightSolid;
      if (clear(context)) return pale ? day : night;
      return pale ? _dayContrast : _nightContrast;
    }
    if (!clear(context)) return GlassLook._solid(tone);
    return switch (tone) {
      Tones.paper => _wideDay,
      Tones.phoneDark => _wideNight,
      _ => _wideDark,
    };
  }

  static GlassLook? lensOf(BuildContext context) =>
      !clear(context) || !GlassBend.supported
      ? null
      : Tones.of(context) == Tones.paper
      ? dayLens
      : nightLens;

  double get ground => pale ? GlassForm.dayGround : GlassForm.nightGround;
  bool get bends => phone != null;
  bool get lens => phone == PhoneGlass.nightLens || phone == PhoneGlass.dayLens;
  double get bendShare => lens ? .27 : GlassForm.bend;

  GlassTone get small => switch (phone) {
    PhoneGlass.contrasted =>
      pale ? GlassTone.contrastDay : GlassTone.contrastNight,
    PhoneGlass.solid => pale ? GlassTone.solidDay : GlassTone.solidNight,
    PhoneGlass.nightLens => GlassTone.nightLens,
    PhoneGlass.dayLens => GlassTone.dayLens,
    _ => pale ? GlassTone.day : GlassTone.night,
  };

  GlassTone get large => switch (phone) {
    PhoneGlass.contrasted =>
      pale ? GlassTone.largeContrastDay : GlassTone.largeContrastNight,
    PhoneGlass.solid =>
      pale ? GlassTone.largeSolidDay : GlassTone.largeSolidNight,
    PhoneGlass.clear => pale ? GlassTone.largeDay : GlassTone.largeNight,
    _ => small,
  };

  (double, double, double) get mark => !pale
      ? GlassForm.nightMark
      : phone == PhoneGlass.clear
      ? GlassForm.dayMark
      : GlassForm.firmDayMark;

  Color chosen(Tones tone, [double? grey]) {
    if (tone == Tones.contrast) return tone.ink;
    final (red, green, blue) = switch (phone) {
      PhoneGlass.contrasted =>
        pale ? ChosenTab.contrastDay : ChosenTab.contrastNight,
      PhoneGlass.solid => pale ? ChosenTab.solidDay : ChosenTab.solidNight,
      _ when tone == Tones.paper => ChosenTab.day(grey ?? .945),
      _ => ChosenTab.night(grey ?? .087),
    };
    return Color.from(
      alpha: 1,
      red: red.clamp(0, 1),
      green: green.clamp(0, 1),
      blue: blue.clamp(0, 1),
    );
  }

  Rect reach(Rect shapes) {
    const spread = GlassForm.shadeOutside + 1;
    return Rect.fromLTRB(
      shapes.left - spread,
      shapes.top - spread + GlassForm.shadeDrop,
      shapes.right + spread,
      shapes.bottom + spread + GlassForm.shadeDrop,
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

  ui.ImageFilter frosted(GlassTone tone) {
    final plain = tone.plainOn(ground, words: tone == large && !pale);
    final share = 1 - plain.page;
    final color = plain.color / share;
    final mixed = plain.gain / share - color;
    final r = .2126 * mixed, g = .7152 * mixed, b = .0722 * mixed;
    final floor = 255 * plain.body / share;
    final soft = ui.ImageFilter.blur(
      sigmaX: tone.blur,
      sigmaY: tone.blur,
      tileMode: TileMode.clamp,
    );
    return ui.ImageFilter.compose(
      inner: plain.curved
          ? ui.ImageFilter.compose(
              inner: soft,
              outer: const ColorFilter.mode(Colors.white, BlendMode.softLight),
            )
          : soft,
      outer: ColorFilter.matrix([
        ...[color + r, g, b, 0, floor],
        ...[r, color + g, b, 0, floor],
        ...[r, g, color + b, 0, floor],
        ...[0, 0, 0, share, 0],
      ]),
    );
  }

  @override
  bool operator ==(Object other) =>
      other is GlassLook &&
      other.pale == pale &&
      other.phone == phone &&
      other.body == body &&
      other.gain == gain &&
      other.blur == blur &&
      other.fill == fill &&
      other.line == line &&
      listEquals(other.edge, edge) &&
      listEquals(other.tint, tint);

  @override
  int get hashCode => Object.hash(pale, phone, body, gain, blur, fill, line);
}
