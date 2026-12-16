import 'package:flutter/material.dart';
import 'package:flutter_svg/flutter_svg.dart';

/// Same licensed paths as ProviderIcons in the Kotlin kit. The surrounding
/// text already names the provider. Server-declared monograms stay separate.
enum ProviderMark {
  openai,
  openrouter,
  claude,
  antigravity;

  Widget glyph(double size, {bool tinted = false}) => Builder(
    builder: (context) => SvgPicture.asset(
      'assets/mark-$name.svg',
      width: size,
      height: size,
      excludeFromSemantics: true,
      colorFilter: ColorFilter.mode(
        tinted && this == claude
            ? const Color(0xffd97757)
            : DefaultTextStyle.of(context).style.color ?? Colors.white,
        BlendMode.srcIn,
      ),
    ),
  );

  Widget get badge => Container(
    width: 40,
    height: 40,
    alignment: Alignment.center,
    decoration: BoxDecoration(
      color: const Color(0x20ffffff),
      borderRadius: BorderRadius.circular(12),
    ),
    child: glyph(24, tinted: true),
  );
}
