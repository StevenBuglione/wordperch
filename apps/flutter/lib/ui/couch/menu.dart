import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../motion.dart';
import '../navigation_mark.dart';
import '../press.dart';
import '../tones.dart';
import '../typography.dart';
import 'glass.dart';
import 'standing.dart';

typedef CouchTab = ({
  Object id,
  String title,
  IconData icon,
  Widget page,
  bool floats,
});

typedef CouchDoorway = ({
  String title,
  IconData icon,
  bool here,
  FocusNode node,
  VoidCallback open,
});

class CouchLabel extends StatelessWidget {
  const CouchLabel(this.title, this.icon, {this.hint, super.key});
  final String title;
  final IconData icon;
  final String? hint;

  static const top = 46.0, height = 70.0;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final hint = this.hint;
    return Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 9,
      children: [
        CustomPaint(
          size: const Size(12, 30),
          painter: _Hook(ink.withValues(alpha: .8)),
        ),
        CouchGlass(
          radius: height / 2,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: height),
            child: Padding(
              padding: EdgeInsetsDirectional.fromSTEB(
                7,
                hint != null && MediaQuery.textScalerOf(context).scale(22) > 26
                    ? 8
                    : 0,
                28,
                hint != null && MediaQuery.textScalerOf(context).scale(22) > 26
                    ? 10
                    : 0,
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: 14,
                children: [
                  _Mark(icon, 56, ink.withValues(alpha: .2)),
                  Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(
                        title,
                        26,
                        weight: FontWeight.w600,
                        tracking: -.3,
                        height: 1.15,
                        lines: 1,
                      ),
                      if (hint != null)
                        text(
                          hint,
                          22,
                          tracking: -.2,
                          height: 1.2,
                          color: ink.withValues(alpha: .74),
                          lines: 1,
                        ),
                    ],
                  ),
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class _Hook extends CustomPainter {
  const _Hook(this.color);
  final Color color;

  @override
  void paint(Canvas canvas, Size size) => canvas.drawPath(
    Path()
      ..moveTo(size.width * .75, size.height * .14)
      ..lineTo(size.width * .3, size.height * .5)
      ..lineTo(size.width * .75, size.height * .86),
    Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 3
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round,
  );

  @override
  bool shouldRepaint(_Hook old) => old.color != color;
}

class _Mark extends StatelessWidget {
  const _Mark(this.icon, this.size, this.ground);
  final IconData icon;
  final double size;
  final Color ground;

  @override
  Widget build(BuildContext context) => Container(
    width: size,
    height: size,
    alignment: Alignment.center,
    decoration: BoxDecoration(color: ground, shape: BoxShape.circle),
    child: NavigationMark(icon, Tones.of(context).ink, size * .54),
  );
}

class CouchMenu extends StatelessWidget {
  const CouchMenu({
    required this.reader,
    required this.doors,
    this.extra,
    super.key,
  });
  final Widget reader;
  final List<CouchDoorway> doors;
  final Widget? extra;

  static const width = 372.0, inset = 36.0;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      borderRadius: BorderRadius.circular(44),
      boxShadow: const [
        BoxShadow(
          color: Color(0x73000000),
          blurRadius: 80,
          offset: Offset(0, 34),
        ),
      ],
    ),
    child: CouchGlass(
      radius: 44,
      child: SizedBox(
        width:
            width *
            (MediaQuery.textScalerOf(context).scale(27) / 27).clamp(1, 2),
        child: Padding(
          padding: const EdgeInsets.fromLTRB(20, 26, 20, 22),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(9, 0, 9, 20),
                child: Row(
                  children: [
                    Expanded(child: reader),
                    const SizedBox(width: 12),
                    const CouchClock(),
                  ],
                ),
              ),
              for (final door in doors)
                Padding(
                  padding: const EdgeInsets.only(top: 10),
                  child: _row(door),
                ),
              if (extra case final more?)
                Padding(
                  padding: const EdgeInsets.fromLTRB(9, 16, 9, 0),
                  child: more,
                ),
            ],
          ),
        ),
      ),
    ),
  );

  Widget _row(CouchDoorway door) => Semantics(
    selected: door.here,
    child: Press(
      door.title,
      door.open,
      Builder(
        builder: (context) {
          final up = Standing.of(context);
          final ink = Tones.of(context).ink;
          return Container(
            constraints: const BoxConstraints(minHeight: 66),
            padding: const EdgeInsets.symmetric(horizontal: 9),
            decoration: door.here && !up
                ? BoxDecoration(
                    color: ink.withValues(alpha: .14),
                    borderRadius: BorderRadius.circular(33),
                  )
                : null,
            child: Row(
              spacing: 15,
              children: [
                _Mark(door.icon, 50, ink.withValues(alpha: .14)),
                Expanded(
                  child: text(
                    door.title,
                    27,
                    weight: up ? FontWeight.w600 : FontWeight.w500,
                    tracking: -.3,
                    lines: 1,
                  ),
                ),
              ],
            ),
          );
        },
      ),
      radius: 33,
      grow: false,
      focusNode: door.node,
    ),
  );
}

class CouchClock extends StatefulWidget {
  const CouchClock({super.key});

  @override
  State<CouchClock> createState() => _CouchClockState();
}

class _CouchClockState extends State<CouchClock> {
  Timer? _next;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _next?.cancel();
    if (TickerMode.valuesOf(context).enabled) _wait();
  }

  void _wait() =>
      _next = Timer(Duration(seconds: 61 - DateTime.now().second), () {
        if (!mounted) return;
        setState(() {});
        _wait();
      });

  @override
  void dispose() {
    _next?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => text(
    MaterialLocalizations.of(context).formatTimeOfDay(
      TimeOfDay.now(),
      alwaysUse24HourFormat: MediaQuery.alwaysUse24HourFormatOf(context),
    ),
    24,
    weight: FontWeight.w500,
    tracking: -.2,
    color: Tones.of(context).ink.withValues(alpha: .74),
    lines: 1,
  );
}

class MenuDoor extends StatelessWidget {
  const MenuDoor({required this.open, required this.child, super.key});
  final bool open;
  final Widget child;

  @override
  Widget build(BuildContext context) => IgnorePointer(
    ignoring: !open,
    child: ExcludeSemantics(
      excluding: !open,
      child: AnimatedOpacity(
        opacity: open ? 1 : 0,
        duration: motion(context, open ? 200 : 150),
        curve: Curves.easeOut,
        child: AnimatedScale(
          scale: open ? 1 : .94,
          alignment: Alignment.topLeft,
          duration: motion(context, 260),
          curve: Curves.easeOutCubic,
          child: TickerMode(enabled: open, child: child),
        ),
      ),
    ),
  );
}
