import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import 'adaptive.dart';
import 'standing_title.dart';
import 'tokens.dart';
import 'tones.dart';
import 'unbroken.dart';

export 'tokens.dart' show PhoneText;

bool get _nativeApple =>
    !kIsWeb &&
    (defaultTargetPlatform == TargetPlatform.iOS ||
        defaultTargetPlatform == TargetPlatform.macOS);

String interfaceFamily(double size) {
  if (!_nativeApple) return 'Inter';
  return size < 20 ? 'CupertinoSystemText' : 'CupertinoSystemDisplay';
}

TextStyle type(
  double size, {
  bool book = false,
  bool bold = false,
  double tracking = 0,
  FontWeight? weight,
  Color color = white,
  double height = 1.26,
  bool optical = false,
}) => TextStyle(
  fontFamily: book ? 'Newsreader' : interfaceFamily(size),
  color: color,
  fontSize: size,
  height: height,
  letterSpacing: tracking,
  fontWeight: weight ?? (bold ? FontWeight.w600 : FontWeight.w400),
  fontVariations: !book && _nativeApple
      ? null
      : [
          ui.FontVariation(
            'wght',
            weight?.value.toDouble() ?? (bold ? 600 : 400),
          ),
          if (optical)
            ui.FontVariation.opticalSize(
              book ? size.clamp(6.0, 72.0) : size.clamp(14.0, 32.0),
            ),
        ],
);
const codeFamily = 'JetBrains Mono';
const _codeSize = .9, _codeRise = .87;

TextStyle codeType(TextStyle around) {
  final weight = (around.fontWeight?.value ?? 400).clamp(500, 800);
  return around.copyWith(
    fontFamily: codeFamily,
    fontFamilyFallback: const ['Inter'],
    fontSize: (around.fontSize ?? 17) * _codeSize,
    height: (around.height ?? 1.26) / _codeSize * _codeRise,
    letterSpacing: 0,
    fontVariations: [ui.FontVariation('wght', weight.toDouble())],
    fontFeatures: const [ui.FontFeature.disable('calt')],
  );
}

Widget dialogWords(String words) =>
    Text(words, style: TextStyle(fontFamily: interfaceFamily(17)));

Widget text(
  String title,
  double size, {
  bool book = false,
  bool label = false,
  bool bold = false,
  double tracking = 0,
  FontWeight? weight,
  Color color = white,
  double height = 1.26,
  bool optical = false,
  int? lines,
  TextAlign? align,
  PhoneText? phone,
  bool heading = false,
}) => Builder(
  builder: (context) {
    final words = Text(
      title,
      style: typeOn(
        context,
        size,
        book: book,
        label: label,
        bold: bold,
        tracking: tracking,
        weight: weight,
        color: color,
        height: height,
        optical: optical,
        phone: phone,
      ),
      maxLines: lines,
      textAlign: align,
      overflow: lines == null ? null : TextOverflow.ellipsis,
    );
    final whole = lines == 1 ? words : Unbroken.of(context, words);
    return heading
        ? Semantics(container: true, header: true, child: whole)
        : whole;
  },
);

TextStyle typeOn(
  BuildContext context,
  double size, {
  bool book = false,
  bool label = false,
  bool bold = false,
  double tracking = 0,
  FontWeight? weight,
  Color color = white,
  double height = 1.26,
  bool optical = false,
  PhoneText? phone,
}) {
  final mobile = displayOf(context).mobile;
  final shown = phone != null && mobile ? phone.size : size;
  final named = label && mobile;
  final strong =
      weight ??
      (!named
          ? null
          : shown < 22
          ? FontWeight.w600
          : FontWeight.w700);
  final boldText = MediaQuery.maybeOf(context)?.boldText == true;
  return type(
    shown,
    book: book || label && !mobile,
    optical: optical || mobile || Tones.of(context) == Tones.phoneDark,
    bold: bold || boldText,
    color: Tones.paint(context, color),
    height: height,
    tracking: named && tracking == 0
        ? -shown * (shown < 22 ? .02 : .03)
        : tracking,
    weight: boldText && (strong?.value ?? 400) < 600 ? FontWeight.w600 : strong,
  );
}

class BarTitle extends StatelessWidget {
  const BarTitle(this.child, {this.most = usual, super.key});

  static const usual = 1.35;
  final Widget child;
  final double most;

  @override
  Widget build(BuildContext context) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: most,
    child: Semantics(header: true, child: Standing(child)),
  );
}

class PhoneTitle extends StatelessWidget {
  const PhoneTitle(this.label, {required this.landscape, super.key});
  final String label;
  final bool landscape;

  @override
  Widget build(BuildContext context) {
    final size = landscape ? 28.0 : 34.0;
    return FittedBox(
      fit: BoxFit.scaleDown,
      alignment: AlignmentDirectional.centerStart,
      child: Semantics(
        header: true,
        child: text(
          label,
          size,
          height: 1.15,
          lines: 1,
          weight: FontWeight.w700,
          tracking: _nativeApple
              ? 0
              : landscape
              ? -.45
              : -.95,
          optical: true,
        ),
      ),
    );
  }
}

Text searchPrompt(
  BuildContext context, {
  required double width,
  required double size,
  required String full,
  required String short,
  String? medium,
}) {
  final available = width / MediaQuery.textScalerOf(context).scale(size);
  final prompt = available >= 16.5
      ? full
      : available >= 10.5
      ? medium ?? short
      : short;
  return Text(
    prompt,
    semanticsLabel: full,
    style: type(
      size,
      color: Tones.of(context).secondary,
      tracking: -.35,
      optical: true,
    ),
    maxLines: 1,
    overflow: TextOverflow.ellipsis,
  );
}
