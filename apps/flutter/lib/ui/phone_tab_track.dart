import 'dart:math' as math;

import 'package:flutter/material.dart';

import 'glass_surface.dart';
import 'motion.dart';

class PhoneTabTrack extends StatefulWidget {
  const PhoneTabTrack({
    required this.index,
    required this.drag,
    required this.gutter,
    required this.unit,
    required this.height,
    required this.row,
    super.key,
  });

  final int index;
  final double? drag;
  final double gutter, unit, height;
  final Widget Function(PhoneTabLens?) row;

  @override
  State<PhoneTabTrack> createState() => _Track();
}

class _Track extends State<PhoneTabTrack> with SingleTickerProviderStateMixin {
  late final _travel = AnimationController(vsync: this, value: 1);
  late double _from = widget.index.toDouble();
  double _startLift = 0;
  int? _pointer;

  double get _target => widget.drag ?? widget.index.toDouble();
  double get _position => _travel.isCompleted
      ? _target
      : _from + (_target - _from) * curve.transform(_travel.value);
  double get _lift =>
      _heightAt(_target, widget.drag != null || _pointer != null);

  double _heightAt(double target, bool held) {
    final t = _travel.value;
    final end = held ? 1.0 : 0.0;
    if (t == 1) return end;
    final lift = _startLift + (end - _startLift) * curve.transform(t);
    final pulse = math.min(1.0, (target - _from).abs()) * math.sin(math.pi * t);
    return lift + (1 - lift) * pulse;
  }

  void _animate(double from, double lift, int millis) {
    _from = from;
    _startLift = lift;
    _travel.duration = Duration(milliseconds: millis);
    _travel.forward(from: 0);
  }

  @override
  void didUpdateWidget(PhoneTabTrack oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.drag != null) {
      _from = widget.drag!;
      _travel.value = 1;
    } else if (oldWidget.drag != null) {
      _pointer = null;
      _animate(oldWidget.drag!, 1, 205);
    } else if (oldWidget.index != widget.index) {
      final t = curve.transform(_travel.value);
      final old = _from + (oldWidget.index - _from) * t;
      _animate(
        old,
        _heightAt(oldWidget.index.toDouble(), _pointer != null),
        285,
      );
    }
  }

  void _touch(PointerDownEvent event) {
    if (!mounted || _pointer != null || event.buttons != 1) return;
    final x = event.localPosition.dx;
    final left = Directionality.of(context) == TextDirection.ltr
        ? x
        : context.size!.width - x;
    final n = ((left - 4 - widget.gutter) / widget.unit).floor();
    if (n != widget.index) return;
    final lift = _lift;
    _pointer = event.pointer;
    _animate(_position, lift, 140);
  }

  void _release(PointerEvent event) {
    if (!mounted || event.pointer != _pointer) return;
    final lift = _lift;
    _pointer = null;
    if (widget.drag == null) _animate(_position, lift, 195);
  }

  @override
  void dispose() {
    _travel.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Listener(
    onPointerDown: _touch,
    onPointerUp: _release,
    onPointerCancel: _release,
    child: AnimatedBuilder(
      animation: _travel,
      builder: (context, _) {
        final lift = _lift;
        final unit = widget.unit, height = widget.height;
        final center = widget.gutter + unit * (_position + .5);
        final width = unit + widget.gutter * 1.6 + 21 * lift;
        final lens = PhoneTabLens(
          _position,
          unit,
          width,
          height + 16 * lift,
          lift,
        );
        return Stack(
          clipBehavior: Clip.none,
          children: [
            const Positioned.fill(
              child: GlassSurface.dock(child: SizedBox.expand()),
            ),
            Padding(
              padding: const EdgeInsets.all(4),
              child: Stack(
                clipBehavior: Clip.none,
                children: [
                  PositionedDirectional(
                    start: center - width / 2,
                    top: -8 * lift,
                    height: lens.height,
                    width: width,
                    child: IgnorePointer(
                      child: DecoratedBox(
                        key: const ValueKey('tab-lens'),
                        decoration: _decoration(lift),
                      ),
                    ),
                  ),
                  widget.row(
                    lift > 0 || _position != widget.index ? lens : null,
                  ),
                ],
              ),
            ),
          ],
        );
      },
    ),
  );
}

BoxDecoration _decoration(double lift) {
  Color blend(int a, int b) => Color.lerp(Color(a), Color(b), lift)!;
  return BoxDecoration(
    borderRadius: BorderRadius.circular(80),
    gradient: LinearGradient(
      begin: Alignment.topCenter,
      end: Alignment.bottomCenter,
      colors: [
        blend(0x6619191e, 0x42ffffff),
        blend(0x8514161c, 0x0affffff),
        blend(0x96151920, 0x16ffffff),
        blend(0x72151920, 0x48ffffff),
      ],
      stops: const [0, .43, .90, 1],
    ),
    border: Border.all(color: blend(0x18ffffff, 0x36ffffff), width: .8),
    boxShadow: [
      if (lift > 0)
        BoxShadow(
          color: Colors.black.withValues(alpha: .16 * lift),
          blurRadius: 7 * lift,
          offset: Offset(0, 2 * lift),
        ),
    ],
  );
}

class PhoneTabLens {
  const PhoneTabLens(
    this.position,
    this.unit,
    this.width,
    this.height,
    this.lift,
  );
  final double position, unit, width, height, lift;

  Widget face(BuildContext context, int index, Widget Function(bool) label) {
    final distance = (position - index) * unit;
    if (distance.abs() >= (width + unit) / 2) return label(false);
    final dx = Directionality.of(context) == TextDirection.rtl
        ? -distance
        : distance;
    final center = Offset(unit / 2 + dx, (height - 16 * lift) / 2);
    final outline = RRect.fromRectAndRadius(
      Rect.fromCenter(center: center, width: width, height: height),
      Radius.circular(height / 2),
    );
    return Stack(
      fit: StackFit.expand,
      clipBehavior: Clip.none,
      children: [
        ClipPath(clipper: _Slice(outline, false), child: label(false)),
        ClipPath(
          clipper: _Slice(outline, true),
          child: Transform.scale(
            alignment: Alignment(.85 * dx / unit, 0),
            scale: 1 + .14 * lift,
            child: label(true),
          ),
        ),
      ],
    );
  }
}

class _Slice extends CustomClipper<Path> {
  const _Slice(this.lens, this.inside);
  final RRect lens;
  final bool inside;

  @override
  Path getClip(Size size) {
    final path = Path()..addRRect(lens);
    if (!inside) {
      path.fillType = PathFillType.evenOdd;
      path.addRect((Offset.zero & size).inflate(4));
    }
    return path;
  }

  @override
  bool shouldReclip(_Slice old) => old.lens != lens || old.inside != inside;
}
