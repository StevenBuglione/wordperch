import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';

class PhoneSwitch extends StatefulWidget {
  const PhoneSwitch(this.value, this.change, {super.key});
  final bool value;
  final ValueChanged<bool>? change;

  @override
  State<PhoneSwitch> createState() => _PhoneSwitchState();
}

class _PhoneSwitchState extends State<PhoneSwitch>
    with TickerProviderStateMixin {
  static const travel = 23.0;
  late final position = AnimationController(vsync: this, value: target);
  late final contact = AnimationController(vsync: this);
  double get target => widget.value ? 1 : 0;
  bool dragging = false;
  bool get reduced => MediaQuery.disableAnimationsOf(context);

  @override
  void dispose() {
    position.dispose();
    contact.dispose();
    super.dispose();
  }

  @override
  void didUpdateWidget(PhoneSwitch old) {
    super.didUpdateWidget(old);
    if (widget.value != old.value || widget.change == null) settle();
  }

  void settle() {
    dragging = false;
    position.animateTo(
      target,
      duration: motion(context, 220),
      curve: Curves.easeOutCubic,
    );
    contact.animateBack(
      0,
      duration: motion(context, 165),
      curve: Curves.easeOutQuad,
    );
  }

  @override
  Widget build(BuildContext context) {
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final tones = Tones.of(context);
    final contrast =
        tones == Tones.contrast || MediaQuery.highContrastOf(context);
    final solid = contrast || AccessScope.opaque(context);
    final active = tones == Tones.paper
        ? const Color(0xff34c759)
        : const Color(0xff30d158);
    final inactive = tones == Tones.paper
        ? const Color(0xffc6c6c8)
        : const Color(0xff5b5b60);
    return IgnorePointer(
      ignoring: widget.change == null,
      child: Listener(
        onPointerCancel: (_) => settle(),
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          excludeFromSemantics: true,
          dragStartBehavior: DragStartBehavior.down,
          onHorizontalDragDown: (_) {
            if (!reduced) {
              contact.animateTo(
                1,
                duration: const Duration(milliseconds: 115),
                curve: Curves.easeOut,
              );
            }
          },
          onHorizontalDragStart: (_) {
            dragging = true;
            position.stop();
          },
          onHorizontalDragUpdate: (event) {
            if (dragging) {
              position.value += event.delta.dx * (rtl ? -1 : 1) / travel;
            }
          },
          onHorizontalDragCancel: settle,
          onHorizontalDragEnd: (_) {
            final next = position.value >= .5;
            if (dragging && next != widget.value) widget.change?.call(next);
            settle();
          },
          child: SizedBox(
            width: 64,
            height: 44,
            child: RepaintBoundary(
              child: AnimatedBuilder(
                animation: Listenable.merge([position, contact]),
                builder: (context, _) {
                  final progress = position.value;
                  final press = reduced ? 0.0 : contact.value;
                  final track = Color.lerp(inactive, active, progress)!;
                  final opacity = widget.change == null && !contrast ? .5 : 1.0;
                  return Stack(
                    clipBehavior: Clip.none,
                    alignment: Alignment.center,
                    children: [
                      Container(
                        height: 28,
                        decoration: ShapeDecoration(
                          color: track.withValues(alpha: opacity),
                          shape: StadiumBorder(
                            side: contrast
                                ? BorderSide(color: tones.ink)
                                : BorderSide.none,
                          ),
                        ),
                      ),
                      PositionedDirectional(
                        start: 2 + travel * progress - 4 * press,
                        child: Container(
                          width: 37 + 8 * press,
                          height: 24 + 9 * press,
                          decoration: ShapeDecoration(
                            color: Colors.white.withValues(
                              alpha: opacity * (solid ? 1 : 1 - .5 * press),
                            ),
                            shape: StadiumBorder(
                              side: BorderSide(
                                width: 1.1,
                                color: Colors.white.withValues(
                                  alpha: .85 * press,
                                ),
                              ),
                            ),
                            shadows: [
                              BoxShadow(
                                color: Colors.black.withValues(alpha: .22),
                                offset: const Offset(0, 1),
                                blurRadius: 3 + 4 * press,
                              ),
                            ],
                          ),
                        ),
                      ),
                    ],
                  );
                },
              ),
            ),
          ),
        ),
      ),
    );
  }
}
