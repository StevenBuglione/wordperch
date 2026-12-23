import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/morph_mark.dart';
import '../live/motion.dart';
import '../live/voice_mark.dart';

class MorphButton extends StatefulWidget {
  const MorphButton(
    this.shape, {
    required this.label,
    required this.run,
    this.enabled = true,
    this.motion,
    this.size = 36,
    super.key,
  });
  final MorphShape shape;
  final String label;
  final VoidCallback run;
  final bool enabled;
  final LiveMotion? motion;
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
    final mark = tone == Tones.paper ? Colors.white : const Color(0xff101012);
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
            final pulse = 1 + .07 * (1 - (2 * morph.value - 1).abs());
            return Transform.scale(
              scale: pulse,
              child: Container(
                width: widget.size,
                height: widget.size,
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: tone.ink,
                ),
                child: SizedBox.square(
                  dimension: widget.size * .66,
                  child: FittedBox(
                    child:
                        widget.motion != null && widget.shape == MorphShape.live
                        ? VoiceMark(widget.motion!, mark)
                        : MorphMark(from, widget.shape, t, mark),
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
