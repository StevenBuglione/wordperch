import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';

class TvStudyOption extends StatelessWidget {
  const TvStudyOption(
    this.title,
    this.choose, {
    required this.selected,
    this.first = false,
    this.label,
    this.letter,
    this.result,
    super.key,
  });

  final String title;
  final String? letter, label;
  final bool selected, first;
  final bool? result;
  final VoidCallback? choose;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final answer = letter != null;
    final radius = answer ? 22.0 : 42.0;
    Widget face(bool focused) {
      final ink = focused ? tones.canvas : tones.ink;
      return AnimatedContainer(
        duration: motion(context, 150),
        curve: Curves.easeOut,
        decoration: BoxDecoration(
          color: focused
              ? tones.ink
              : selected
              ? tones.accent.withValues(alpha: .20)
              : tones.surface(context),
          borderRadius: BorderRadius.circular(radius),
          border: Border.all(
            width: 2,
            color: selected && !focused
                ? tones.accent
                : ink.withValues(alpha: .12),
          ),
        ),
        constraints: BoxConstraints(minHeight: answer ? 94 : 62),
        padding: EdgeInsets.symmetric(
          horizontal: answer ? 26 : 21,
          vertical: 10,
        ),
        child: Row(
          mainAxisSize: answer ? MainAxisSize.max : MainAxisSize.min,
          spacing: answer ? 22 : 10,
          children: [
            if (result != null || !answer && selected)
              WpGlyph(
                result == false ? Icons.close : Icons.check,
                size: answer ? 34 : 25,
                color: ink,
              )
            else if (letter != null)
              text(letter!, 25, bold: true, color: ink.withValues(alpha: .78)),
            Flexible(
              child: text(
                title,
                answer ? 31 : 25,
                color: ink,
                weight: FontWeight.w500,
              ),
            ),
          ],
        ),
      );
    }

    final tap = choose;
    return Semantics(
      selected: selected,
      child: tap == null
          ? Semantics(
              label: label ?? title,
              excludeSemantics: true,
              child: face(false),
            )
          : Press(
              label ?? title,
              tap,
              Builder(builder: (c) => face(Focus.of(c).hasPrimaryFocus)),
              first: first,
              solidFocus: true,
              radius: radius,
              grow: false,
            ),
    );
  }
}
