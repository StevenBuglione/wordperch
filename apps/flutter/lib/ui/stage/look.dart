import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../cover_tint.dart';
import '../tones.dart';
import '../typography.dart';
import 'anchors.dart';
import 'copy.dart';

class StageLook {
  const StageLook({
    required this.ink,
    required this.quiet,
    required this.canvas,
    required this.first,
    required this.second,
    required this.link,
    required this.paper,
    required this.glowFirst,
    required this.glowSecond,
    required this.board,
    required this.boardEdge,
  });

  factory StageLook.from(Tones tone, CoverTint tint) {
    final paper = tone == Tones.paper;
    Color lit(Color color) {
      final own = HSLColor.fromColor(color);
      return own
          .withSaturation(own.saturation.clamp(.3, .74))
          .withLightness(paper ? .32 : .74)
          .toColor();
    }

    Color own(Color color, double low, double high, double light) {
      final hue = HSLColor.fromColor(color);
      if (hue.saturation < .09) return hue.withLightness(light).toColor();
      return hue
          .withSaturation(hue.saturation.clamp(low, high))
          .withLightness(light)
          .toColor();
    }

    return StageLook(
      ink: tone.ink,
      quiet: tone == Tones.phoneDark ? const Color(0xffb4b4bc) : tone.secondary,
      canvas: tone.navigationCanvas,
      first: lit(tint.end),
      second: lit(tint.start),
      link: tone.accent,
      paper: paper,
      glowFirst: own(tint.end, .55, .88, paper ? .60 : .69),
      glowSecond: own(tint.start, .55, .88, paper ? .52 : .53),
      board: own(tint.start, .40, .66, paper ? .42 : .30),
      boardEdge: own(tint.start, .45, .70, paper ? .50 : .46),
    );
  }

  final Color ink, quiet, canvas, first, second, link;
  final Color glowFirst, glowSecond, board, boardEdge;
  final bool paper;

  Color get leaf => paper ? const Color(0xfffffaf0) : const Color(0xffd9c2a3);
  Color get leafDark =>
      paper ? const Color(0xffdccdb4) : const Color(0xff3c2c24);
  Color get leafDeep =>
      paper ? const Color(0xff8a775e) : const Color(0xff0d0908);
  Color get rim => paper ? const Color(0xffa8967a) : const Color(0xffe6d5bb);
  Color get rimDark =>
      paper ? const Color(0xffc4b498) : const Color(0xff8c7864);

  static const margin = 24.0;
  static const largest = 1.4;
  static const stroke = 1.5;
  static const settle = Cubic(.32, .72, 0, 1);
  static const moving = Duration(milliseconds: 820);
  static const arriving = Duration(milliseconds: 520);

  TextStyle title([Color? color, double size = 38]) => type(
    size,
    weight: FontWeight.w700,
    color: color ?? ink,
    height: 1.1,
    tracking: size * -.032,
    optical: true,
  );
  TextStyle name([Color? color, double size = 20]) => type(
    size,
    weight: FontWeight.w600,
    color: color ?? ink,
    height: 1.16,
    tracking: size * -.022,
    optical: true,
  );
  TextStyle detail([Color? color]) =>
      type(17, color: color ?? quiet, height: 1.3, tracking: -.25);
  TextStyle small([Color? color]) => type(
    14,
    weight: FontWeight.w500,
    color: color ?? quiet,
    height: 1.2,
    tracking: -.05,
  );
  TextStyle page([Color? color]) =>
      type(21.5, book: true, color: color ?? ink, height: 1.53);
  TextStyle said(double size, [Color? color]) => type(
    size,
    optical: true,
    color: color ?? ink,
    height: size > 26 ? 1.24 : 1.36,
    tracking: size * -.018,
  );
  TextStyle kept([double size = 23]) => spoken(size, first);
  TextStyle spoken(double size, [Color? color]) => type(
    size,
    book: true,
    optical: true,
    color: color ?? ink,
    height: size > 30 ? 1.17 : 1.3,
    tracking: size * -.017,
  );
}

class StageScope extends InheritedWidget {
  const StageScope({
    required this.look,
    required this.touch,
    required this.anchors,
    required this.copy,
    required super.child,
    this.still = false,
    this.carried,
    this.leaving = false,
    this.settled = false,
    this.asking = false,
    this.hearing = false,
    this.asks = true,
    this.live = false,
    this.reading,
    this.said,
    this.cover,
    this.book,
    super.key,
  });
  final StageLook look;
  final StageAnchors anchors;
  final StageCopy copy;
  final String? carried;
  final bool leaving, settled, asking, hearing, asks, live;
  final int? reading;
  final ValueListenable<String>? said;
  final ImageProvider? cover;
  final Rect? book;
  final void Function(String thing, Object? value, String words) touch;
  final bool still;

  static StageScope of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<StageScope>()!;

  @override
  bool updateShouldNotify(StageScope old) =>
      old.still != still ||
      old.carried != carried ||
      old.leaving != leaving ||
      old.asking != asking ||
      old.hearing != hearing ||
      old.asks != asks ||
      old.live != live ||
      old.reading != reading ||
      old.cover != cover ||
      old.look.ink != look.ink ||
      old.look.first != look.first ||
      old.look.second != look.second;
}
