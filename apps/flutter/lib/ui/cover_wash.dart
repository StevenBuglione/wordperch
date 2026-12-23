import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'cover_colors.dart';
import 'scroll_value.dart';
import 'tones.dart';

class CoverWash extends StatefulWidget {
  const CoverWash({
    required this.colors,
    required this.playing,
    required this.immersive,
    required this.dim,
    required this.child,
    this.detailsScroll,
    super.key,
  });

  final CoverColors colors;
  final ScrollController? detailsScroll;
  final bool playing, immersive;
  final double dim;
  final Widget child;

  @override
  State<CoverWash> createState() => _CoverWash();
}

class _CoverWash extends State<CoverWash> with SingleTickerProviderStateMixin {
  late final drift = AnimationController(
    vsync: this,
    duration: const Duration(seconds: 26),
  );

  void syncMotion() {
    final active =
        widget.immersive &&
        widget.playing &&
        !MediaQuery.disableAnimationsOf(context) &&
        !MediaQuery.highContrastOf(context) &&
        !AccessScope.opaque(context) &&
        TickerMode.valuesOf(context).enabled;
    if (active == drift.isAnimating) return;
    if (active) {
      drift.repeat();
    } else {
      drift.stop();
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    syncMotion();
  }

  @override
  void didUpdateWidget(CoverWash oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.playing != oldWidget.playing ||
        widget.immersive != oldWidget.immersive) {
      syncMotion();
    }
  }

  @override
  void dispose() {
    drift.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final light = CustomPaint(
      foregroundPainter: _WashPainter(
        widget.colors,
        widget.immersive,
        widget.dim,
        drift,
      ),
      child: widget.child,
    );
    final scroll = widget.detailsScroll;
    if (scroll == null && widget.immersive) return light;
    final anchor = widget.colors.primary;
    final paper = scroll == null
        ? phoneCanvas
        : anchor
              .withLightness(.125)
              .withSaturation(anchor.saturation * .62)
              .toColor();
    final reduced = MediaQuery.disableAnimationsOf(context);
    Widget wash(double reach) => RepaintBoundary(
      child: DecoratedBox(
        position: DecorationPosition.foreground,
        decoration: BoxDecoration(
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [
              paper.withValues(alpha: 0),
              paper.withValues(alpha: .4),
              paper,
            ],
            stops: [.34 / reach, .5 / reach, .69 / reach],
          ),
        ),
        child: FractionallySizedBox(
          alignment: Alignment.topCenter,
          heightFactor: 1 / reach,
          child: light,
        ),
      ),
    );
    if (scroll == null) return wash(1);
    return ColoredBox(
      color: paper,
      child: LayoutBuilder(
        builder: (_, bounds) => ScrollValue<double>(
          source: scroll,
          read: () => scroll.positions.length == 1
              ? (scroll.offset * (reduced ? 1.0 : .82)).clamp(
                  0.0,
                  bounds.maxHeight,
                )
              : 0,
          child: OverflowBox(
            alignment: Alignment.topCenter,
            minHeight: bounds.maxHeight * 2.2,
            maxHeight: bounds.maxHeight * 2.2,
            child: wash(2.2),
          ),
          builder: (_, y, child) =>
              Transform.translate(offset: Offset(0, -y), child: child),
        ),
      ),
    );
  }
}

class _WashPainter extends CustomPainter {
  _WashPainter(this.colors, this.player, this.dim, this.drift)
    : super(repaint: drift);
  final CoverColors colors;
  final bool player;
  final double dim;
  final Animation<double> drift;

  @override
  void paint(Canvas canvas, Size size) {
    final frame = Offset.zero & size;
    final p = drift.value * math.pi * 2;
    final x = math.sin(p), y = math.sin(p * 2);
    Color tint(HSLColor color, double light, double intensity) => color
        .withLightness(light)
        .withSaturation(color.saturation * intensity)
        .toColor();

    final base = colors.primary, accent = colors.accent;
    void fill(Gradient gradient) =>
        canvas.drawRect(frame, Paint()..shader = gradient.createShader(frame));
    void glow(
      double left,
      double top,
      double radius,
      Color color,
      double alpha,
    ) {
      canvas.drawRect(
        frame,
        Paint()
          ..shader = RadialGradient(
            colors: [
              color.withValues(alpha: alpha),
              color.withValues(alpha: alpha * .73),
              color.withValues(alpha: 0),
            ],
            stops: const [0, .42, 1],
            radius: radius,
            center: Alignment(left * 2 - 1, top * 2 - 1),
          ).createShader(frame),
      );
    }

    fill(
      LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [
          tint(base, .25, .78).withValues(alpha: .82),
          tint(base, .19, .86).withValues(alpha: .57),
          tint(base, .12, .61).withValues(alpha: .89),
        ],
        stops: const [0, .46, 1],
      ),
    );
    glow(.95 - x * .16, .17 + y * .08, 1.05, tint(base, .42, .90), .89);
    glow(.025 + x * .18, .30 + y * .07, .84, tint(accent, .49, .91), .94);
    glow(.16 - x * .15, .01 + y * .04, .56, tint(base, .26, .75), .79);
    if (player) {
      glow(1.0 + y * .16, .60 - x * .12, .89, tint(accent, .37, .88), .64);
      glow(.06 + y * .19, .74 - x * .09, 1.06, tint(base, .29, .93), .73);
    }
    fill(
      LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        colors: [
          const Color(0x52000000),
          Colors.transparent,
          Colors.black.withValues(alpha: player ? .18 : .24),
          Colors.black.withValues(alpha: player ? .33 : .88),
          Colors.black.withValues(alpha: player ? .35 : 1),
        ],
        stops: player
            ? const [0, .30, .46, .68, 1]
            : const [0, .24, .39, .62, .78],
      ),
    );
    canvas.drawColor(Colors.black.withValues(alpha: dim), BlendMode.srcOver);
  }

  @override
  bool shouldRepaint(_WashPainter old) =>
      old.colors != colors ||
      old.player != player ||
      old.dim != dim ||
      old.drift != drift;
}
