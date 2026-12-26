import 'package:material_ui/material_ui.dart';

import '../press.dart';
import '../tones.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'glass.dart';
import 'standing.dart';

class CouchButton extends StatelessWidget {
  const CouchButton(
    this.name,
    this.icon,
    this.run, {
    this.hold,
    this.first = false,
    this.round = false,
    this.edge = false,
    this.wide = false,
    this.value,
    this.face,
    this.node,
    super.key,
  });
  final String name;
  final IconData? icon;
  final VoidCallback run;
  final VoidCallback? hold;
  final bool first, round, edge, wide;
  final String? value;
  final Widget? face;
  final FocusNode? node;

  static const tall = 76.0;

  static double heightIn(BuildContext context) =>
      MediaQuery.textScalerOf(context).scale(29).clamp(29.0, 58.0) - 29 + tall;

  @override
  Widget build(BuildContext context) {
    final height = heightIn(context);
    return Press(
      [name, ?value].join(', '),
      run,
      Builder(
        builder: (context) {
          final up = Standing.of(context);
          return Stack(
            clipBehavior: Clip.none,
            children: [
              CouchGlass(
                radius: height / 2,
                presence: up ? 0 : 1,
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(height / 2),
                    color: wide && !up
                        ? Tones.of(context).ink.withValues(alpha: .12)
                        : null,
                  ),
                  child: SizedBox(
                    height: height,
                    child: _face(context, height),
                  ),
                ),
              ),
              if (round && up) _name(context, height),
            ],
          );
        },
      ),
      onLongPress: hold,
      first: first,
      focusNode: node,
      radius: height / 2,
    );
  }

  Widget _face(BuildContext context, double height) {
    final ink = Tones.of(context).ink;
    if (round) {
      return SizedBox(
        width: height,
        child: Center(child: WpGlyph(icon, size: 33, color: ink)),
      );
    }
    if (face case final own?) {
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 40),
        child: Center(widthFactor: 1, child: own),
      );
    }
    return ConstrainedBox(
      constraints: const BoxConstraints(minWidth: 160),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 36),
        child: Row(
          mainAxisSize: wide ? MainAxisSize.max : MainAxisSize.min,
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: 14,
          children: [
            if (icon case final mark?) WpGlyph(mark, size: 32, color: ink),
            text(
              name,
              30,
              weight: FontWeight.w600,
              tracking: -.3,
              lines: 1,
              color: ink,
            ),
            if (value case final said?)
              text(said, 27, color: ink.withValues(alpha: .66)),
          ],
        ),
      ),
    );
  }

  Widget _name(BuildContext context, double height) => Positioned(
    top: height + 14,
    left: edge ? -400 : -200,
    right: edge ? 0 : -200,
    child: ToneScope(
      Tones.couch,
      child: Align(
        alignment: edge ? Alignment.topRight : Alignment.topCenter,
        child: text(
          name,
          25,
          weight: FontWeight.w600,
          tracking: -.2,
          lines: 1,
          color: Tones.couch.ink,
        ),
      ),
    ),
  );
}
