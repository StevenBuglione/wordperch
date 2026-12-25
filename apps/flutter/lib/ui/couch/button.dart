import 'package:material_ui/material_ui.dart';

import '../press.dart';
import '../tones.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'standing.dart';

class CouchButton extends StatelessWidget {
  const CouchButton(
    this.name,
    this.icon,
    this.run, {
    this.hold,
    this.first = false,
    this.round = false,
    this.value,
    super.key,
  });
  final String name;
  final IconData? icon;
  final VoidCallback run;
  final VoidCallback? hold;
  final bool first, round;
  final String? value;

  static const tall = 72.0;

  @override
  Widget build(BuildContext context) {
    final height =
        MediaQuery.textScalerOf(context).scale(29).clamp(29.0, 58.0) -
        29 +
        tall;
    return Press(
      [name, ?value].join(', '),
      run,
      Builder(
        builder: (context) {
          final ink = Tones.of(context).ink;
          return Container(
            height: height,
            constraints: round
                ? BoxConstraints.tightFor(width: height)
                : const BoxConstraints(minWidth: 168),
            padding: round ? null : const EdgeInsets.symmetric(horizontal: 34),
            decoration: BoxDecoration(
              color: Standing.of(context) ? null : ink.withValues(alpha: .16),
              borderRadius: BorderRadius.circular(height),
            ),
            alignment: round ? Alignment.center : null,
            child: round
                ? WpGlyph(icon, size: 32, color: ink)
                : Row(
                    mainAxisSize: MainAxisSize.min,
                    mainAxisAlignment: MainAxisAlignment.center,
                    spacing: 14,
                    children: [
                      if (icon case final mark?)
                        WpGlyph(mark, size: 31, color: ink),
                      text(
                        name,
                        29,
                        weight: FontWeight.w600,
                        tracking: -.3,
                        lines: 1,
                      ),
                      if (value case final said?)
                        text(said, 27, color: ink.withValues(alpha: .66)),
                    ],
                  ),
          );
        },
      ),
      onLongPress: hold,
      first: first,
      radius: height,
    );
  }
}
