import 'dart:ui' show lerpDouble;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/orb_light.dart';
import '../../ui/wp_glyph.dart';
import 'motion.dart';

const cornerOrb = 52.0, cornerReach = 64.0, pageOrb = 68.0;

double centreOrb(double tall) => (tall * .2014).clamp(84.0, 176.0);

class OrbDot extends StatelessWidget {
  const OrbDot(this.colors, {required this.size, super.key});
  final OrbColors colors;
  final double size;

  @override
  Widget build(BuildContext context) {
    final second = colors.second;
    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        gradient: RadialGradient(
          center: const Alignment(-.3, -.45),
          radius: .95,
          colors: [
            Color.lerp(second, Colors.white, .5)!,
            second,
            Color.lerp(second, Colors.black, .4)!,
          ],
          stops: const [0, .5, 1],
        ),
      ),
    );
  }
}

class LiveOrb extends StatefulWidget {
  const LiveOrb(this.motion, {required this.size, super.key});
  final LiveMotion motion;
  final double size;

  @override
  State<LiveOrb> createState() => _LiveOrbState();
}

class _LiveOrbState extends State<LiveOrb> {
  OrbLight? light;
  late final hush = ValueNotifier(widget.motion.hush);

  void _hushed() => hush.value = widget.motion.hush;

  @override
  void initState() {
    super.initState();
    widget.motion.addListener(_hushed);
    OrbLight.prepare();
    OrbLight.program.addListener(_ready);
    _ready();
  }

  @override
  void didUpdateWidget(LiveOrb old) {
    super.didUpdateWidget(old);
    if (old.motion == widget.motion) return;
    old.motion.removeListener(_hushed);
    widget.motion.addListener(_hushed);
  }

  @override
  void dispose() {
    widget.motion.removeListener(_hushed);
    hush.dispose();
    OrbLight.program.removeListener(_ready);
    light?.dispose();
    super.dispose();
  }

  void _ready() {
    final program = OrbLight.program.value;
    if (program == null || light != null) return;
    setState(() => light = OrbLight(program));
  }

  @override
  Widget build(BuildContext context) => SizedBox.square(
    dimension: widget.size,
    child: Stack(
      clipBehavior: Clip.none,
      fit: StackFit.expand,
      children: [
        RepaintBoundary(
          child: CustomPaint(
            painter: _OrbPainter(
              widget.motion,
              light,
              MediaQuery.devicePixelRatioOf(context),
              Tones.of(context) == Tones.paper,
            ),
          ),
        ),
        ValueListenableBuilder(
          valueListenable: hush,
          builder: (context, hushed, child) =>
              Opacity(opacity: hushed.clamp(0, 1), child: child),
          child: Center(
            child: WpGlyph(
              Icons.mic_off_rounded,
              size:
                  widget.size *
                  lerpDouble(
                    .54,
                    .34,
                    ((widget.size - cornerOrb) / 70).clamp(0, 1),
                  )!,
              color: Colors.white,
            ),
          ),
        ),
      ],
    ),
  );
}

class _OrbPainter extends CustomPainter {
  _OrbPainter(this.motion, this.light, this.ratio, this.paper)
    : super(repaint: motion);
  final LiveMotion motion;
  final OrbLight? light;
  final double ratio;
  final bool paper;

  @override
  void paint(Canvas canvas, Size size) {
    final center = size.center(Offset.zero);
    final radius = size.width / 2 * motion.scale;
    final (:first, :second) = motion.colors;
    final tint = (first: first, second: second, paper: paper);
    if (light case final light?) {
      light.paint(canvas, center, radius, ratio, motion.pose, tint, size.width);
    } else {
      OrbLight.plain(canvas, center, radius, motion.pose, tint);
    }
  }

  @override
  bool shouldRepaint(_OrbPainter old) =>
      old.light != light ||
      old.paper != paper ||
      old.ratio != ratio ||
      old.motion != motion;
}
