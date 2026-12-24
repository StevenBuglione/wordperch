import 'package:material_ui/material_ui.dart';

import '../../ui/tones.dart';
import '../../ui/typography.dart';

enum AnswerDesign { today, clear, bookish }

class AnswerLook extends InheritedWidget {
  const AnswerLook(this.design, {required super.child, super.key});
  final AnswerDesign design;

  static AnswerDesign of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<AnswerLook>()?.design ??
      AnswerDesign.today;

  static bool on(BuildContext context) => of(context) != AnswerDesign.today;

  @override
  bool updateShouldNotify(AnswerLook old) => old.design != design;
}

class AnswerType {
  const AnswerType._(this.serif, this.ink, this.quiet, this.heavier);

  factory AnswerType.of(BuildContext context) {
    final tone = Tones.of(context);
    return AnswerType._(
      AnswerLook.of(context) == AnswerDesign.bookish,
      tone.ink,
      tone.secondary,
      MediaQuery.boldTextOf(context),
    );
  }

  final bool serif, heavier;
  final Color ink, quiet;

  static const paragraph = 15.0, item = 9.0;
  double get size => serif ? 19.5 : 17;
  Color get soft => ink.withValues(alpha: .93);

  FontWeight _heavy(FontWeight weight) =>
      heavier && weight.value < 600 ? FontWeight.w600 : weight;

  TextStyle get body => type(
    size,
    book: serif,
    height: serif ? 1.44 : 1.5,
    tracking: serif ? 0 : -.18,
    color: soft,
    weight: _heavy(FontWeight.w400),
    optical: true,
  );
  TextStyle get large => serif
      ? type(
          25,
          book: true,
          height: 1.2,
          tracking: -.35,
          color: ink,
          weight: FontWeight.w600,
          optical: true,
        )
      : type(
          22,
          height: 1.24,
          tracking: -.55,
          color: ink,
          weight: FontWeight.w700,
          optical: true,
        );
  TextStyle get small => serif
      ? type(
          20,
          book: true,
          height: 1.3,
          tracking: -.1,
          color: ink,
          weight: FontWeight.w700,
          optical: true,
        )
      : type(
          17,
          height: 1.35,
          tracking: -.24,
          color: ink,
          weight: FontWeight.w600,
          optical: true,
        );
  TextStyle get quote => type(
    serif ? 21 : 20,
    book: true,
    height: 1.42,
    color: ink,
    weight: _heavy(FontWeight.w400),
    optical: true,
  );
  TextStyle get cell => body.copyWith(fontSize: serif ? 18 : 16, height: 1.36);
  TextStyle get label => type(
    14,
    color: quiet,
    weight: FontWeight.w500,
    tracking: -.05,
    height: 1.3,
    optical: true,
  );
  TextStyle get mark => type(
    12.5,
    color: ink.withValues(alpha: .8),
    weight: FontWeight.w500,
    height: 1.2,
    tracking: 0,
    optical: true,
  );

  TextStyle strong(TextStyle style) {
    final weight = serif ? FontWeight.w700 : FontWeight.w600;
    if ((style.fontWeight?.value ?? 400) >= weight.value) return style;
    return style.copyWith(
      color: ink,
      fontWeight: weight,
      fontVariations: [
        for (final axis in style.fontVariations ?? const <FontVariation>[])
          if (axis.axis != 'wght') axis,
        FontVariation('wght', weight.value.toDouble()),
      ],
    );
  }
}
