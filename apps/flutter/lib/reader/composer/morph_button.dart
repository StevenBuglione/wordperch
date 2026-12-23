import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/leaves.dart';
import '../../ui/morph_mark.dart';

class MorphButton extends StatefulWidget {
  const MorphButton(
    this.shape, {
    required this.label,
    required this.run,
    required this.colors,
    this.enabled = true,
    this.size = 36,
    super.key,
  });
  final MorphShape shape;
  final String label;
  final VoidCallback run;
  final LeafColors colors;
  final bool enabled;
  final double size;

  @override
  State<MorphButton> createState() => _MorphButtonState();
}

class _MorphButtonState extends State<MorphButton>
    with SingleTickerProviderStateMixin {
  late MorphShape from = widget.shape;
  late final morph = AnimationController(vsync: this, value: 1);

  @override
  void didUpdateWidget(MorphButton old) {
    super.didUpdateWidget(old);
    if (old.shape == widget.shape) return;
    from = old.shape;
    if (MediaQuery.disableAnimationsOf(context)) {
      morph.value = 1;
    } else {
      morph
        ..duration = const Duration(milliseconds: 340)
        ..forward(from: 0);
    }
  }

  @override
  void dispose() {
    morph.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final colors = widget.colors;
    double live(MorphShape shape) => shape == MorphShape.live ? 1 : 0;
    return Press(
      widget.label,
      widget.enabled ? widget.run : () {},
      AnimatedOpacity(
        opacity: widget.enabled ? 1 : .34,
        duration: motion(context, 180),
        child: AnimatedBuilder(
          animation: morph,
          builder: (context, _) {
            final t = Curves.easeInOutCubicEmphasized.transform(morph.value);
            final glow = live(from) + (live(widget.shape) - live(from)) * t;
            final pulse = 1 + .07 * (1 - (2 * morph.value - 1).abs());
            Color fill(Color tint) => Color.lerp(tone.ink, tint, glow)!;
            return Transform.scale(
              scale: pulse,
              child: Container(
                width: widget.size,
                height: widget.size,
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  gradient: LinearGradient(
                    begin: Alignment.topLeft,
                    end: Alignment.bottomRight,
                    colors: [fill(colors.start), fill(colors.end)],
                  ),
                ),
                child: SizedBox.square(
                  dimension: widget.size * .66,
                  child: FittedBox(
                    child: MorphMark(
                      from,
                      widget.shape,
                      t,
                      Color.lerp(
                        tone.isDark || tone == Tones.contrast
                            ? const Color(0xff101012)
                            : tone.canvas,
                        Colors.white,
                        glow,
                      )!,
                    ),
                  ),
                ),
              ),
            );
          },
        ),
      ),
      grow: false,
    );
  }
}
