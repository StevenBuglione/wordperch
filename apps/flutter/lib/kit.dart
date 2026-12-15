import 'dart:math' as math;
import 'dart:ui' as ui;
import 'package:flutter/material.dart';
import 'books.dart';
import 'presets.dart';

const base = Color(0xff0a0a0b),
    gold = Color(0xffffc35c),
    muted = Color(0xffc6c5c4),
    glass = Color(0x20ffffff),
    white = Color(0xfff8f8fa);
const curve = Curves.easeOutCubic;
Duration motion(BuildContext c, int ms) => MediaQuery.disableAnimationsOf(c)
    ? Duration.zero
    : Duration(milliseconds: ms);

TextStyle type(
  double size, {
  bool book = false,
  bool bold = false,
  Color color = white,
  double height = 1.26,
}) => TextStyle(
  fontFamily: book ? 'Newsreader' : 'Inter',
  color: color,
  fontSize: size,
  height: height,
  letterSpacing: book ? -size * .014 : -size * .013,
  fontWeight: bold ? FontWeight.w600 : FontWeight.w400,
  fontVariations: [
    ui.FontVariation('wght', bold ? 620 : 420),
    if (book) ui.FontVariation('opsz', size.clamp(14, 72)),
  ],
);
Widget text(
  String title,
  double size, {
  bool book = false,
  bool bold = false,
  Color color = white,
  double height = 1.26,
  int? lines,
  TextAlign? align,
}) => Text(
  title,
  style: type(size, book: book, bold: bold, color: color, height: height),
  maxLines: lines,
  textAlign: align,
  overflow: lines == null ? null : TextOverflow.ellipsis,
);
Widget gap(double n) => SizedBox(width: n, height: n);
BoxDecoration pane({double radius = 100, Color fill = glass, Color? line}) =>
    BoxDecoration(
      color: fill,
      borderRadius: BorderRadius.circular(radius),
      border: line == null ? null : Border.all(color: line),
    );
Widget between(List<Widget> children) =>
    Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: children);

class Press extends StatefulWidget {
  const Press(
    this.name,
    this.run,
    this.child, {
    super.key,
    this.first = false,
    this.radius = 100,
  });
  final String name;
  final Widget child;
  final VoidCallback run;
  final double radius;
  final bool first;
  @override
  State<Press> createState() => _PressState();
}

class _PressState extends State<Press> {
  bool focus = false, over = false, down = false;
  @override
  Widget build(BuildContext context) {
    final tv = MediaQuery.sizeOf(context).width >= 1800;
    return Semantics(
      button: true,
      label: widget.name,
      excludeSemantics: true,
      onTap: widget.run,
      child: FocusableActionDetector(
        autofocus: widget.first,
        mouseCursor: SystemMouseCursors.click,
        onShowFocusHighlight: (v) => setState(() => focus = v),
        onFocusChange: (v) {
          if (v)
            Scrollable.ensureVisible(
              context,
              alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd,
              duration: motion(context, 170),
            );
        },
        onShowHoverHighlight: (v) => setState(() => over = v),
        actions: {
          ActivateIntent: CallbackAction<ActivateIntent>(
            onInvoke: (_) {
              widget.run();
              return null;
            },
          ),
        },
        child: GestureDetector(
          onTap: widget.run,
          behavior: HitTestBehavior.opaque,
          onTapDown: (_) => setState(() => down = true),
          onTapCancel: () => setState(() => down = false),
          onTapUp: (_) => setState(() => down = false),
          child: AnimatedScale(
            scale: down
                ? 0.96
                : focus && tv
                ? 1.055
                : over
                ? 1.025
                : 1,
            curve: curve,
            duration: motion(context, 140),
            child: DecoratedBox(
              position: DecorationPosition.foreground,
              decoration: BoxDecoration(
                color: over ? const Color(0x11ffffff) : null,
                borderRadius: BorderRadius.circular(widget.radius),
                border: focus
                    ? Border.all(color: gold, width: tv ? 4 : 2)
                    : null,
              ),
              child: widget.child,
            ),
          ),
        ),
      ),
    );
  }
}

Widget action(
  String name,
  IconData? icon,
  VoidCallback run, {
  bool primary = false,
  bool only = false,
  bool flat = false,
  bool first = false,
  bool tv = false,
  double? size,
  Color? tint,
  bool arrow = false,
}) {
  final h = size ?? (tv ? 66 : 46);
  final ink = tint ?? (primary ? base : white);
  return Press(
    name,
    run,
    Container(
      height: h,
      width: only ? h : null,
      padding: EdgeInsets.symmetric(
        horizontal: only
            ? 0
            : flat
            ? 7
            : tv
            ? 26
            : 16,
      ),
      decoration: flat
          ? null
          : pane(fill: primary ? white : glass, line: const Color(0x18ffffff)),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          if (icon != null)
            Icon(
              icon,
              color: ink,
              size: only
                  ? h * .47
                  : tv
                  ? 28
                  : 20,
            ),
          if (!only) ...[
            if (icon != null) gap(8),
            text(name, tv ? 24 : 16, color: ink, bold: primary),
            if (arrow)
              Icon(Icons.keyboard_arrow_down_rounded, color: ink, size: 18),
          ],
        ],
      ),
    ),
    first: first,
  );
}

Widget circle(
  String name,
  IconData icon,
  VoidCallback run, {
  bool primary = false,
  bool flat = false,
  double size = 44,
  bool first = false,
  Color? tint,
}) => action(
  name,
  icon,
  run,
  primary: primary,
  flat: flat,
  only: true,
  size: size,
  first: first,
  tint: tint,
);

Future<void> sheet(BuildContext context, String title, Widget child) {
  final tv = MediaQuery.sizeOf(context).width >= 1800;
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    showDragHandle: true,
    backgroundColor: const Color(0xff1c1c1e),
    constraints: BoxConstraints(maxWidth: tv ? 860 : 570),
    sheetAnimationStyle: MediaQuery.disableAnimationsOf(context)
        ? AnimationStyle.noAnimation
        : null,
    builder: (c) => SafeArea(
      child: SingleChildScrollView(
        padding: EdgeInsets.fromLTRB(
          22,
          0,
          22,
          36 + MediaQuery.viewInsetsOf(c).bottom,
        ),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            between([
              Flexible(child: text(title, tv ? 34 : 22, bold: true)),
              circle('Close', Icons.close, () => Navigator.pop(c)),
            ]),
            gap(16),
            child,
          ],
        ),
      ),
    ),
  );
}

Widget option(
  BuildContext c,
  String name,
  IconData icon,
  VoidCallback run, {
  bool selected = false,
}) {
  final tv = MediaQuery.sizeOf(c).width >= 1800;
  return Press(
    name,
    () {
      Navigator.pop(c);
      run();
    },
    Container(
      height: tv ? 90 : 58,
      padding: const EdgeInsets.symmetric(horizontal: 14),
      decoration: pane(radius: 14, fill: selected ? glass : Colors.transparent),
      child: Row(
        children: [
          Icon(icon, size: tv ? 34 : 22, color: selected ? gold : muted),
          gap(14),
          Expanded(child: text(name, tv ? 28 : 17, lines: 1)),
          if (selected) const Icon(Icons.check, color: gold),
        ],
      ),
    ),
    radius: 14,
  );
}

class Jacket extends StatelessWidget {
  const Jacket(
    this.id,
    this.width, {
    super.key,
    this.height,
    this.light = false,
  });
  final int id;
  final double width;
  final double? height;
  final bool light;
  @override
  Widget build(BuildContext context) {
    final radius = BorderRadius.circular(light ? 0 : width / 22);
    final slot = (id - 1) % 6;
    final image = Image.asset(
      'assets/${id == 0
          ? "river-gate"
          : id <= 6
          ? "library-review"
          : "more-jackets"}.jpg',
      fit: light || id != 0 ? BoxFit.fill : BoxFit.cover,
      filterQuality: FilterQuality.medium,
      excludeFromSemantics: true,
    );
    return Semantics(
      label: books[id].title,
      image: true,
      child: Container(
        width: width,
        height: height ?? width / (id == 0 ? 0.71 : .68),
        decoration: BoxDecoration(
          borderRadius: radius,
          boxShadow: light
              ? null
              : [
                  BoxShadow(
                    color: Colors.black54,
                    blurRadius: width * .12,
                    offset: Offset(0, width * .04),
                  ),
                ],
        ),
        child: ClipRRect(
          borderRadius: radius,
          child: Stack(
            fit: StackFit.expand,
            children: [
              if (id == 0)
                image
              else if (id == 10)
                CustomPaint(
                  painter: _Signal(),
                  child: light
                      ? null
                      : Column(
                          children: [
                            gap(width * .11),
                            text('Signal Fire', width * .155, book: true),
                            const Spacer(),
                            text('M A E   L I N D E N', width * .063),
                            gap(width * .11),
                          ],
                        ),
                )
              else
                Transform.scale(
                  scale: 1.012,
                  child: FractionallySizedBox(
                    widthFactor: 3,
                    heightFactor: 2,
                    alignment: Alignment((slot % 3) - 1, (slot ~/ 3) * 2 - 1),
                    child: image,
                  ),
                ),
              if (!light)
                DecoratedBox(
                  decoration: BoxDecoration(
                    borderRadius: radius,
                    border: Border.all(color: const Color(0x2bffffff)),
                    gradient: const LinearGradient(
                      colors: [
                        Colors.black45,
                        Colors.white24,
                        Colors.black38,
                        Colors.transparent,
                      ],
                      stops: [0, .02, .045, .07],
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Signal extends CustomPainter {
  @override
  void paint(Canvas c, Size s) {
    final r = Offset.zero & s;
    const ink = Color(0xff352720), sun = Color(0xffffdf96);
    c.drawRect(
      r,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [ink, ink, sun, ink],
          stops: [0, .37, .62, .97],
        ).createShader(r),
    );
    final center = Offset(s.width * .46, s.height * .55);
    final line = Paint()
      ..color = ink
      ..strokeWidth = s.width * .012;
    for (int n = -3; n < 8; n++) {
      c.drawLine(center, Offset(n * s.width / 4, s.height * .9), line);
    }
    for (int n = 0; n < 7; n++) {
      final y = (.56 + math.pow(n / 7, 2) * .36) * s.height;
      c.drawLine(Offset(0, y), Offset(s.width, y), line);
    }
    c.drawCircle(center, s.width * .05, Paint()..color = sun);
  }

  @override
  bool shouldRepaint(_Signal old) => false;
}

// Blur a small rendering of the selected jacket. Never blur the editor or a screen capture.
class Light extends StatelessWidget {
  const Light(this.id, {super.key, this.dim = 0});
  final int id;
  final double dim;
  @override
  Widget build(BuildContext context) => RepaintBoundary(
    child: ClipRect(
      child: LayoutBuilder(
        builder: (c, b) => Stack(
          fit: StackFit.expand,
          children: [
            Center(
              child: Transform.scale(
                scale: 6.6,
                child: ImageFiltered(
                  imageFilter: ui.ImageFilter.blur(
                    sigmaX: 8.5,
                    sigmaY: 8.5,
                    tileMode: TileMode.clamp,
                  ),
                  child: Jacket(
                    id,
                    b.maxWidth * .20,
                    height: b.maxHeight * .20,
                    light: true,
                  ),
                ),
              ),
            ),
            const DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: [
                    Color(0x440a0a0b),
                    Color(0x160a0a0b),
                    Color(0xc90a0a0b),
                    base,
                  ],
                  stops: [0, .42, .77, 1],
                ),
              ),
            ),
            const DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  colors: [
                    Color(0x700a0a0b),
                    Color(0x000a0a0b),
                    Color(0x000a0a0b),
                    Color(0x700a0a0b),
                  ],
                  stops: [0, .44, .56, 1],
                ),
              ),
            ),
            if (dim > 0) ColoredBox(color: base.withValues(alpha: dim)),
          ],
        ),
      ),
    ),
  );
}

typedef Open = void Function(Scene);
