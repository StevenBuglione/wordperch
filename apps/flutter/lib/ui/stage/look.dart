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

    return StageLook(
      ink: tone.ink,
      quiet: tone == Tones.phoneDark ? const Color(0xffb4b4bc) : tone.secondary,
      canvas: tone.navigationCanvas,
      first: lit(tint.end),
      second: lit(tint.start),
      link: tone.accent,
      paper: paper,
    );
  }

  final Color ink, quiet, canvas, first, second, link;
  final bool paper;

  static const margin = 24.0;
  static const stroke = 1.5;
  static const settle = Cubic(.32, .72, 0, 1);
  static const moving = Duration(milliseconds: 820);
  static const arriving = Duration(milliseconds: 520);

  TextStyle title([Color? color]) => type(
    32,
    weight: FontWeight.w700,
    color: color ?? ink,
    height: 1.12,
    tracking: -1,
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
  TextStyle kept() => spoken(23, first);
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
    this.reading,
    this.cover,
    this.book,
    super.key,
  });
  final StageLook look;
  final StageAnchors anchors;
  final StageCopy copy;
  final String? carried;
  final bool leaving;
  final int? reading;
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
      old.reading != reading ||
      old.cover != cover ||
      old.look.ink != look.ink ||
      old.look.first != look.first ||
      old.look.second != look.second;
}
