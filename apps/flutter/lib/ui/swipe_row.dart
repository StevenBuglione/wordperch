import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/physics.dart';
import 'package:material_ui/material_ui.dart';

import 'hand_speed.dart';
import 'haptics.dart';
import 'press.dart';
import 'wp_glyph.dart';

typedef SwipeAction = ({
  String label,
  IconData icon,
  Color color,
  VoidCallback run,
});

class SwipeRow extends StatefulWidget {
  const SwipeRow({
    required this.actions,
    required this.opened,
    required this.child,
    this.tucked = false,
    super.key,
  });
  final bool tucked;
  final List<SwipeAction> actions;
  final ValueNotifier<Object?> opened;
  final Widget child;

  @override
  State<SwipeRow> createState() => _SwipeRowState();
}

class _SwipeRowState extends State<SwipeRow>
    with SingleTickerProviderStateMixin {
  static const _button = 44.0, _space = 10.0;
  late final shift = AnimationController.unbounded(vsync: this);
  double width = 1;
  bool far = false;

  double get room => widget.actions.length * (_button + _space) + 6;

  @override
  void initState() {
    super.initState();
    widget.opened.addListener(_other);
  }

  @override
  void didUpdateWidget(SwipeRow old) {
    super.didUpdateWidget(old);
    if (old.opened == widget.opened) return;
    old.opened.removeListener(_other);
    widget.opened.addListener(_other);
  }

  @override
  void dispose() {
    widget.opened.removeListener(_other);
    shift.dispose();
    super.dispose();
  }

  void _other() {
    if (widget.opened.value != this && shift.value > 0) _go(0);
  }

  void _go(double to, [double speed = 0]) {
    if (MediaQuery.disableAnimationsOf(context)) {
      shift.value = to;
      return;
    }
    unawaited(
      shift.animateWith(
        SpringSimulation(
          SpringDescription.withDurationAndBounce(
            duration: const Duration(milliseconds: 360),
            bounce: .08,
          ),
          shift.value,
          to,
          speed,
          snapToEnd: true,
        ),
      ),
    );
  }

  void _move(DragUpdateDetails drag) {
    final next = shift.value - drag.primaryDelta!;
    shift.value = math.max(0, next);
    final past = next > math.max(room + 60, width * .62);
    if (past == far) return;
    far = past;
    Haptics.set();
  }

  void _end(DragEndDetails end) {
    final speed = -(end.primaryVelocity ?? 0);
    if (far) {
      far = false;
      _go(0);
      widget.opened.value = null;
      widget.actions.last.run();
      return;
    }
    final open = speed > 260 || speed > -260 && shift.value > room * .5;
    if (open) widget.opened.value = this;
    if (!open && widget.opened.value == this) widget.opened.value = null;
    _go(open ? room : 0, speed);
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      width = box.maxWidth;
      return HandDetector(
        onHorizontalDragStart: (_) {
          shift.stop();
          if (widget.opened.value != this) widget.opened.value = null;
        },
        onHorizontalDragUpdate: _move,
        onHorizontalDragEnd: _end,
        onHorizontalDragCancel: () => _go(shift.value > room * .5 ? room : 0),
        child: AnimatedBuilder(
          animation: shift,
          child: widget.child,
          builder: (context, child) {
            final x = shift.value;
            final bare = x <= .5;
            return Stack(
              clipBehavior: Clip.none,
              children: [
                if (!bare)
                  Positioned.fill(
                    child: ExcludeSemantics(
                      child: Row(
                        mainAxisAlignment: MainAxisAlignment.end,
                        children: [
                          for (final (i, action) in widget.actions.indexed)
                            _action(i, action, x),
                        ],
                      ),
                    ),
                  ),
                _Tuck(
                  widget.tucked ? x : 0,
                  child: Transform.translate(
                    offset: Offset(bare ? 0 : -x, 0),
                    child: IgnorePointer(ignoring: !bare, child: child),
                  ),
                ),
                if (!bare)
                  Positioned(
                    left: 0,
                    top: 0,
                    bottom: 0,
                    width: math.max(0, width - x),
                    child: GestureDetector(
                      behavior: HitTestBehavior.opaque,
                      onTap: () => widget.opened.value = null,
                    ),
                  ),
              ],
            );
          },
        ),
      );
    },
  );

  Widget _action(int i, SwipeAction action, double x) {
    final last = i == widget.actions.length - 1;
    final shown = (x / room - (widget.actions.length - 1 - i) * .18).clamp(
      0.0,
      1.0,
    );
    final stretch = last ? math.max(0.0, x - room) : 0.0;
    return Padding(
      padding: const EdgeInsetsDirectional.only(start: _space),
      child: Opacity(
        opacity: far && !last ? 0 : shown,
        child: Transform.scale(
          scale: .4 + .6 * shown,
          child: Press(
            action.label,
            () {
              widget.opened.value = null;
              _go(0);
              action.run();
            },
            Container(
              width: _button + stretch,
              height: _button,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                color: action.color,
                borderRadius: BorderRadius.circular(_button / 2),
              ),
              child: WpGlyph(action.icon, size: 20, color: Colors.white),
            ),
            grow: false,
          ),
        ),
      ),
    );
  }
}

class _Tuck extends StatelessWidget {
  const _Tuck(this.pulled, {required this.child});
  final double pulled;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final t = (pulled / 28).clamp(0.0, 1.0);
    return ClipRect(
      clipper: _Column(14 * (1 - t)),
      clipBehavior: t == 0 ? Clip.none : Clip.hardEdge,
      child: ShaderMask(
        blendMode: BlendMode.dstIn,
        shaderCallback: (box) => LinearGradient(
          colors: [
            Colors.white.withValues(alpha: 1 - t),
            Colors.white.withValues(alpha: 1 - t * .55),
            Colors.white,
          ],
          stops: const [0, .5, 1],
        ).createShader(Rect.fromLTWH(0, 0, 40, box.height)),
        child: child,
      ),
    );
  }
}

class _Column extends CustomClipper<Rect> {
  const _Column(this.spill);
  final double spill;

  @override
  Rect getClip(Size size) =>
      Rect.fromLTRB(-spill, -8, size.width + 14, size.height + 8);

  @override
  bool shouldReclip(_Column oldClipper) => oldClipper.spill != spill;
}
