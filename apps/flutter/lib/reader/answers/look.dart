import 'package:material_ui/material_ui.dart';

import '../../ui/tones.dart';
import '../../ui/typography.dart';

class AnswerType {
  const AnswerType._(this.ink, this.quiet, this.heavier);

  factory AnswerType.of(BuildContext context) {
    final tone = Tones.of(context);
    return AnswerType._(
      tone.ink,
      tone.secondary,
      MediaQuery.boldTextOf(context),
    );
  }

  final bool heavier;
  final Color ink, quiet;

  static const size = 17.0, paragraph = 15.0, item = 9.0;
  Color get soft => ink.withValues(alpha: .93);

  FontWeight _heavy(FontWeight weight) =>
      heavier && weight.value < 600 ? FontWeight.w600 : weight;

  TextStyle get body => type(
    size,
    height: 1.5,
    tracking: -.18,
    color: soft,
    weight: _heavy(FontWeight.w400),
    optical: true,
  );
  TextStyle get large => type(
    22,
    height: 1.24,
    tracking: -.55,
    color: ink,
    weight: FontWeight.w700,
    optical: true,
  );
  TextStyle get small => type(
    17,
    height: 1.35,
    tracking: -.24,
    color: ink,
    weight: FontWeight.w600,
    optical: true,
  );
  TextStyle get quote => type(
    20,
    book: true,
    height: 1.42,
    color: ink,
    weight: _heavy(FontWeight.w400),
    optical: true,
  );
  TextStyle get cell => body.copyWith(fontSize: 16, height: 1.36);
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
    const weight = FontWeight.w600;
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

double glyphBeside(BuildContext context, double size) =>
    MediaQuery.textScalerOf(
      context,
    ).scale(size).clamp(size, size * _largestGlyph);

const _largestGlyph = 1.6;
