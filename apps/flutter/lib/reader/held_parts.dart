import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/faded_picture.dart';
import '../ui/menu_hold.dart';
import '../ui/menu_look.dart';
import '../ui/wp_glyph.dart';
import 'facts.dart';
import 'held_card.dart';

class HeldArriving extends StatelessWidget {
  const HeldArriving(
    this.shown,
    this.part, {
    required this.from,
    required this.child,
    this.picture = false,
    super.key,
  });
  final Animation<double> shown;
  final Interval part;
  final Offset Function(double shown) from;
  final bool picture;
  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: shown,
    child: child,
    builder: (_, child) {
      final seen = part.transform(shown.value.clamp(0, 1));
      final moved = Transform.translate(
        offset: from(shown.value),
        child: child,
      );
      return picture
          ? FadedPicture(seen, child: moved)
          : Opacity(opacity: seen, child: moved);
    },
  );
}

class HeldRule extends StatelessWidget {
  const HeldRule({super.key});

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 16),
    child: SizedBox(
      height: .66,
      child: ColoredBox(color: Tones.of(context).ink.withValues(alpha: .16)),
    ),
  );
}

class HeldHead extends StatelessWidget {
  const HeldHead(
    this.title,
    this.detail, {
    required this.spoken,
    required this.start,
    required this.open,
    super.key,
  });
  final String title, spoken;
  final List<String> detail;
  final double start;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final large = MenuLook.of(context).large;
    final quiet = GlassSurface.quiet(context, Tones.of(context).coverCaption);
    return Press(
      spoken,
      open,
      Container(
        constraints: const BoxConstraints(minHeight: HeldCardSize.head),
        padding: EdgeInsetsDirectional.fromSTEB(start, 14, 14, 14),
        child: Row(
          spacing: 12,
          children: [
            Expanded(
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 2,
                children: [
                  text(
                    title,
                    17,
                    weight: FontWeight.w600,
                    height: 1.2,
                    tracking: -.32,
                    lines: large ? 4 : 2,
                  ),
                  Facts(
                    detail,
                    15,
                    height: 1.25,
                    tracking: -.2,
                    lines: large ? 4 : 2,
                    color: quiet,
                  ),
                ],
              ),
            ),
            WpGlyph(
              Icons.keyboard_arrow_up,
              size: 24 * MenuLook.of(context).marks,
              color: quiet,
            ),
          ],
        ),
      ),
      grow: false,
      radius: HeldCardSize.corner,
    );
  }
}

Decoration? heldChoice(BuildContext context, {required bool chosen}) =>
    chosen && Tones.of(context) == Tones.contrast
    ? ShapeDecoration(
        shape: RoundedSuperellipseBorder(
          side: const BorderSide(color: Colors.white, width: 1.5),
          borderRadius: BorderRadius.circular(MenuLook.round),
        ),
      )
    : null;

class HeldLine extends StatelessWidget {
  const HeldLine(
    this.name,
    this.mark,
    this.run, {
    this.chosen = false,
    super.key,
  });
  final String name;
  final IconData mark;
  final VoidCallback run;
  final bool chosen;

  @override
  Widget build(BuildContext context) => Semantics(
    selected: chosen,
    child: MenuChoice(
      name,
      run,
      child: Container(
        constraints: const BoxConstraints(minHeight: 46),
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        decoration: heldChoice(context, chosen: chosen),
        child: Row(
          spacing: 14,
          children: [
            WpGlyph(
              mark,
              size: MenuLook.mark * MenuLook.of(context).marks,
              color: chosen
                  ? GlassSurface.selection(context)
                  : Tones.of(context).ink,
            ),
            Expanded(
              child: text(
                name,
                MenuLook.words,
                tracking: -.25,
                color: chosen ? GlassSurface.selection(context) : white,
              ),
            ),
          ],
        ),
      ),
    ),
  );
}
