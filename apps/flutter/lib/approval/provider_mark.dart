import 'package:flutter_svg/flutter_svg.dart';
import 'package:material_ui/material_ui.dart';

enum ProviderMark {
  openai,
  openrouter,
  claude,
  antigravity;

  static const _plugin = 'wordperch-';

  static ProviderMark? of(String? provider) => switch (provider) {
    final id? when id.startsWith(_plugin) => of(id.substring(_plugin.length)),
    'openai' || 'chatgpt' || 'codex' => openai,
    'openrouter' => openrouter,
    'anthropic' || 'claude' => claude,
    'google' || 'gemini' || 'antigravity' => antigravity,
    _ => null,
  };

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
