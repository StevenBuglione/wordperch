import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook/block.dart';
import '../../../kit.dart';
import '../../../ui/adaptive.dart';
import '../../../ui/cover_tint.dart';
import '../../../ui/notebook/pen.dart';
import '../../../ui/notebook/visuals/look.dart' show readableOn;
import '../../i18n/language.dart';

class PageLook {
  PageLook(
    this.tone,
    this.tint,
    this.words, {
    required this.bold,
    required this.phone,
  });
  final Tones tone;
  final CoverTint tint;
  final ReaderStrings words;
  final bool bold, phone;

  factory PageLook.of(BuildContext context, CoverTint tint) => PageLook(
    Tones.of(context),
    tint,
    context.words,
    bold: MediaQuery.boldTextOf(context),
    phone: displayOf(context).mobile,
  );

  Color get glow => tone == Tones.contrast ? tone.accent : tint.start;
  late final Color accent = readableOn(tone.navigationCanvas, glow, ratio: 5.4);
  Color get second => tone == Tones.contrast ? tone.ink : tint.end;
  Color get soft => tone.coverCaption;
  Color get hint => tone.ink.withValues(alpha: tone == Tones.paper ? .5 : .52);
  bool get paper => tone == Tones.paper;

  TextStyle style(LineKind? kind, {bool exact = false}) => switch (kind) {
    LineKind.heading => type(
      20,
      weight: FontWeight.w700,
      height: 1.25,
      tracking: -.4,
      color: tone.ink,
      optical: true,
    ),
    LineKind.passage => type(
      22,
      book: true,
      height: 1.24,
      tracking: -.3,
      weight: bold ? FontWeight.w600 : FontWeight.w400,
      color: tone.ink,
      optical: true,
    ).copyWith(fontStyle: FontStyle.italic),
    LineKind.prompt => type(
      22,
      book: !phone,
      height: 1.14,
      tracking: -.3,
      weight: bold || phone ? FontWeight.w600 : FontWeight.w400,
      color: tone.ink,
      optical: true,
    ),
    _ => type(
      17,
      height: 1.48,
      tracking: -.1,
      weight: bold ? FontWeight.w600 : FontWeight.w400,
      color: tone.ink,
      optical: true,
    ),
  };

  TextStyle get title => type(
    34,
    book: !phone,
    height: 1.05,
    tracking: -.9,
    weight: bold || phone ? FontWeight.w700 : FontWeight.w500,
    color: tone.ink,
    optical: true,
  );

  PenLook pen(LineKind? kind) => (
    style: style(kind),
    align: TextAlign.start,
    hint: switch (kind) {
      LineKind.prompt => words.pagesHintQuestion,
      LineKind.heading => words.pagesHintHeading,
      LineKind.passage => words.pagesHintQuote,
      _ => words.pagesHintLine,
    },
    hintColor: hint,
    ink: accent,
  );

  PenLook get titlePen => (
    style: title,
    align: TextAlign.start,
    hint: words.pagesHintTitle,
    hintColor: hint,
    ink: accent,
  );
}
