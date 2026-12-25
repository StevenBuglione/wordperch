import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/couch/glass.dart';
import '../../../ui/couch/standing.dart';
import '../../../ui/wp_glyph.dart';

class PausePill extends StatelessWidget {
  const PausePill(
    this.name, {
    required this.lit,
    this.chosen = false,
    super.key,
  });
  final String name;
  final bool lit, chosen;

  static const tall = 66.0;

  @override
  Widget build(BuildContext context) => _Key(
    lit: lit,
    chosen: chosen,
    child: Padding(
      padding: const EdgeInsets.symmetric(horizontal: 30),
      child: Center(
        widthFactor: 1,
        child: text(
          name,
          27,
          weight: FontWeight.w600,
          tracking: -.2,
          lines: 1,
          color: (lit ? Tones.focused : Tones.dark).ink,
        ),
      ),
    ),
  );
}

class PauseRound extends StatelessWidget {
  const PauseRound(this.name, this.icon, {required this.lit, super.key});
  final String name;
  final IconData icon;
  final bool lit;

  static const tall = 72.0;

  @override
  Widget build(BuildContext context) => Stack(
    clipBehavior: Clip.none,
    children: [
      _Key(
        lit: lit,
        tall: tall,
        child: SizedBox(
          width: tall,
          child: Center(
            child: WpGlyph(
              icon,
              size: 33,
              color: (lit ? Tones.focused : Tones.dark).ink,
            ),
          ),
        ),
      ),
      if (lit)
        Positioned(
          bottom: tall + 14,
          left: -200,
          right: -200,
          child: text(
            name,
            25,
            weight: FontWeight.w600,
            align: TextAlign.center,
            lines: 1,
          ),
        ),
    ],
  );
}

class _Key extends StatelessWidget {
  const _Key({
    required this.lit,
    required this.child,
    this.chosen = false,
    this.tall = PausePill.tall,
  });
  final bool lit, chosen;
  final double tall;
  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedScale(
    scale: lit ? 1.06 : 1,
    duration: motion(context, 180),
    curve: Curves.easeOutCubic,
    child: CouchGlass(
      radius: tall / 2,
      presence: lit ? 0 : 1,
      child: Container(
        height: tall,
        decoration: lit
            ? CouchLook.filled(tall / 2)
            : BoxDecoration(
                color: chosen ? const Color(0x2effffff) : null,
                borderRadius: BorderRadius.circular(tall / 2),
              ),
        child: child,
      ),
    ),
  );
}
