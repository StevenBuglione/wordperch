import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'page.dart';
import 'shell.dart';

class FullPage extends StatelessWidget {
  const FullPage({
    required this.body,
    this.title,
    this.note,
    this.cover,
    this.dock = const [],
    super.key,
  });
  final List<Widget> body, dock;
  final String? title, note, cover;

  @override
  Widget build(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    return Stack(
      fit: StackFit.expand,
      children: [
        if (cover != null) BookSky(cover!, strength: .55),
        Padding(
          padding: EdgeInsets.only(top: safe.top + 56, bottom: safe.bottom + 6),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (title != null)
                Padding(
                  padding: const EdgeInsets.fromLTRB(22, 4, 22, 0),
                  child: Text(
                    title!,
                    style: type(
                      27,
                      weight: FontWeight.w700,
                      tracking: -.7,
                      height: 1.12,
                    ),
                  ),
                ),
              if (note != null)
                Padding(
                  padding: const EdgeInsets.fromLTRB(22, 5, 22, 0),
                  child: Text(
                    note!,
                    style: type(15, color: cardQuiet, height: 1.32),
                  ),
                ),
              Expanded(
                child: Stack(fit: StackFit.expand, children: body),
              ),
              if (dock.isNotEmpty)
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 12),
                  child: Column(mainAxisSize: MainAxisSize.min, children: dock),
                ),
            ],
          ),
        ),
      ],
    );
  }
}

Size drawWords(
  Canvas canvas,
  String text,
  Offset at,
  TextStyle style, {
  Alignment anchor = Alignment.center,
  double width = double.infinity,
  int? lines,
  Rect? within,
}) {
  final painter = TextPainter(
    text: TextSpan(text: text, style: style),
    textAlign: anchor.x < 0
        ? TextAlign.left
        : anchor.x > 0
        ? TextAlign.right
        : TextAlign.center,
    textDirection: TextDirection.ltr,
    maxLines: lines,
  )..layout(maxWidth: width);
  var corner =
      at -
      Offset(
        painter.width * (anchor.x + 1) / 2,
        painter.height * (anchor.y + 1) / 2,
      );
  if (within != null) {
    corner = Offset(
      corner.dx.clamp(
        within.left,
        math.max(within.left, within.right - painter.width),
      ),
      corner.dy,
    );
  }
  painter.paint(canvas, corner);
  return painter.size;
}

Paint glowPaint(Color color, double blur, [double alpha = 1]) => Paint()
  ..color = color.withValues(alpha: alpha.clamp(0, 1))
  ..maskFilter = MaskFilter.blur(BlurStyle.normal, blur);

const inkBrown = Color(0xff2a1d15);

class Paper extends StatelessWidget {
  const Paper({
    required this.child,
    this.tone = const Color(0xfff6ecdc),
    this.padding = const EdgeInsets.all(18),
    this.radius = 18,
    this.lift = 1,
    super.key,
  });
  final Widget child;
  final Color tone;
  final EdgeInsets padding;
  final double radius, lift;
  @override
  Widget build(BuildContext context) => Container(
    padding: padding,
    decoration: BoxDecoration(
      borderRadius: BorderRadius.circular(radius),
      gradient: LinearGradient(
        begin: Alignment.topLeft,
        end: Alignment.bottomRight,
        colors: [tone, Color.lerp(tone, const Color(0xffa88a66), .24)!],
      ),
      boxShadow: [
        BoxShadow(
          color: Color.fromRGBO(0, 0, 0, .3 + .16 * (lift - 1)),
          blurRadius: 16 * lift,
          offset: Offset(0, 7 * lift),
        ),
      ],
    ),
    child: child,
  );
}

class Follow extends StatelessWidget {
  const Follow(
    this.value,
    this.builder, {
    this.ms = 620,
    this.ease = const Cubic(.16, 1, .3, 1),
    super.key,
  });
  final double value;
  final Widget Function(BuildContext context, double value) builder;
  final int ms;
  final Curve ease;
  @override
  Widget build(BuildContext context) => TweenAnimationBuilder<double>(
    tween: Tween(end: value),
    duration: motion(context, ms),
    curve: ease,
    builder: (context, v, _) => builder(context, v),
  );
}

class RoundTap extends StatelessWidget {
  const RoundTap(this.icon, this.name, this.run, {this.color, super.key});
  final IconData icon;
  final String name;
  final VoidCallback run;
  final Color? color;
  @override
  Widget build(BuildContext context) => Semantics(
    button: true,
    label: name,
    child: GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: run,
      child: Container(
        width: 48,
        height: 48,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: (color ?? Colors.white).withValues(alpha: .16),
        ),
        child: WpGlyph(icon, size: 23, color: color ?? Colors.white),
      ),
    ),
  );
}

class SoftEdges extends StatelessWidget {
  const SoftEdges({
    required this.child,
    this.top = 36,
    this.bottom = 36,
    super.key,
  });
  final Widget child;
  final double top, bottom;
  @override
  Widget build(BuildContext context) => ShaderMask(
    blendMode: BlendMode.dstIn,
    shaderCallback: (r) => LinearGradient(
      begin: Alignment.topCenter,
      end: Alignment.bottomCenter,
      colors: const [
        Color(0x00ffffff),
        Colors.white,
        Colors.white,
        Color(0x00ffffff),
      ],
      stops: [
        0,
        (top / r.height).clamp(0, .5),
        (1 - bottom / r.height).clamp(.5, 1),
        1,
      ],
    ).createShader(r),
    child: child,
  );
}
