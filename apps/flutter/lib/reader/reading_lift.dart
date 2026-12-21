import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/glass_flight.dart';
import '../ui/wp_glyph.dart';
import 'player_motion.dart';
import 'portrait_dock.dart';

class ReadingLaunch {
  static const coverHeight = 99.0;
  ReadingLaunch(this.dock, this.release, this.cover, this.title);
  final Rect dock, release;
  final Widget cover;
  final String title;
  final ready = Completer<void>();
}

class ReadingLift extends StatefulWidget {
  const ReadingLift({
    required this.open,
    required this.dismiss,
    required this.cover,
    required this.title,
    required this.child,
    super.key,
  });
  final ValueChanged<ReadingLaunch> open;
  final VoidCallback dismiss;
  final Widget cover, child;
  final String title;

  @override
  State<ReadingLift> createState() => _ReadingLift();
}

class _ReadingLift extends State<ReadingLift>
    with SingleTickerProviderStateMixin {
  late final rise = AnimationController.unbounded(vsync: this);
  late Rect origin;
  double travel = 0;
  bool holding = false;

  @override
  void dispose() {
    rise.dispose();
    super.dispose();
  }

  Rect get dock {
    final box = context.findRenderObject()! as RenderBox;
    return box.localToGlobal(Offset.zero) & box.size;
  }

  void begin(DragStartDetails event) {
    if (ModalRoute.isCurrentOf(context) != true) return;
    origin = dock;
    rise.stop();
    holding = true;
    travel = rise.value;
  }

  void move(DragUpdateDetails event) {
    if (!holding) return;
    travel = (travel - event.delta.dy).clamp(-60.0, origin.top);
    if (!MediaQuery.disableAnimationsOf(context)) rise.value = travel;
  }

  void finish([DragEndDetails? event]) {
    if (!holding) return;
    holding = false;
    final speed = event?.primaryVelocity ?? 0;
    if (event != null && ModalRoute.isCurrentOf(context) == true) {
      if (speed < -260 || (speed < 120 && travel >= 58)) {
        final start = dock;
        widget.open(
          ReadingLaunch(
            start,
            DockOpening.lift(start, MediaQuery.sizeOf(context), rise.value),
            widget.cover,
            widget.title,
          ),
        );
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted && !holding) rise.value = 0;
        });
        return;
      }
      if (speed > 260 || (speed > -120 && travel <= -36)) {
        widget.dismiss();
        return;
      }
    }
    rise.animateTo(
      0,
      duration: motion(context, 245),
      curve: Curves.easeOutCubic,
    );
  }

  @override
  Widget build(BuildContext context) => GestureDetector(
    behavior: HitTestBehavior.opaque,
    excludeFromSemantics: true,
    dragStartBehavior: DragStartBehavior.down,
    onVerticalDragStart: begin,
    onVerticalDragUpdate: move,
    onVerticalDragEnd: finish,
    onVerticalDragCancel: finish,
    child: Listener(
      onPointerCancel: (_) => finish(),
      child: AnimatedBuilder(
        animation: rise,
        child: widget.child,
        builder: (context, child) {
          final up = rise.value;
          if (up <= 0) {
            return Transform.translate(
              offset: Offset(0, -up * .35),
              child: child,
            );
          }
          final start = origin;
          final frame = DockOpening.lift(start, MediaQuery.sizeOf(context), up);
          return SizedBox(
            height: start.height,
            child: Stack(
              clipBehavior: Clip.none,
              children: [
                Positioned(
                  left: frame.left - start.left,
                  top: frame.top - start.top,
                  width: frame.width,
                  height: frame.height,
                  child: IgnorePointer(
                    child: _Jacket(frame, widget.cover, widget.title),
                  ),
                ),
              ],
            ),
          );
        },
      ),
    ),
  );
}

double _corner(Rect frame) =>
    math.min(frame.top * .22, math.min(38, frame.height / 2));

class _Jacket extends StatelessWidget {
  const _Jacket(this.frame, this.cover, this.title);
  final Rect frame;
  final Widget cover;
  final String title;

  @override
  Widget build(BuildContext context) {
    final height = frame.height;
    final t = Curves.easeOutCubic.transform(
      ((height - PortraitDock.height) / 260).clamp(0, 1),
    );
    final outgoing = 1 - const Interval(0, .19).transform(t);
    final caption = const Interval(.79, 1, curve: Curves.easeOut).transform(t);
    final size = 35 + t * (ReadingLaunch.coverHeight - 35);
    final dx = 12 + t * ((frame.width - size * .675) / 2 - 12);
    final dy = (height - size - t * 34) / 2;
    return ExcludeSemantics(
      child: DefaultTextStyle(
        style: const TextStyle(decoration: TextDecoration.none),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(_corner(frame)),
          child: Stack(
            fit: StackFit.expand,
            children: [
              if (t < 1)
                GlassSurface.dock(
                  captioned: true,
                  radius: _corner(frame),
                  child: const SizedBox.expand(),
                ),
              ColoredBox(color: Tones.phoneDark.raised.withValues(alpha: t)),
              PositionedDirectional(
                start: dx,
                top: dy,
                height: size,
                child: FittedBox(child: cover),
              ),
              if (outgoing > 0) ...[
                PositionedDirectional(
                  start: dx + size * .675 + 10,
                  end: 46,
                  top: (height - 30) / 2,
                  height: 30,
                  child: Align(
                    alignment: AlignmentDirectional.centerStart,
                    child: text(
                      title,
                      17,
                      weight: FontWeight.w600,
                      lines: 1,
                      height: 1.15,
                      tracking: -.32,
                      color: Colors.white.withValues(alpha: outgoing),
                    ),
                  ),
                ),
                PositionedDirectional(
                  end: 14,
                  top: (height - 24) / 2,
                  child: WpGlyph(
                    Icons.keyboard_arrow_up,
                    color: Colors.white.withValues(alpha: outgoing),
                    size: 24,
                  ),
                ),
              ],
              if (caption > 0)
                Positioned(
                  top: dy + size + 10,
                  left: 16,
                  right: 16,
                  child: Center(
                    child: text(
                      title,
                      17,
                      weight: FontWeight.w600,
                      lines: 1,
                      height: 1.15,
                      tracking: -.32,
                      color: Colors.white.withValues(alpha: caption),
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

class ReadingSheet extends StatefulWidget {
  const ReadingSheet(this.launch, this.animation, this.child, {super.key});
  final ReadingLaunch launch;
  final Animation<double> animation;
  final Widget child;

  @override
  State<ReadingSheet> createState() => _ReadingSheet();
}

class _ReadingSheet extends State<ReadingSheet>
    with SingleTickerProviderStateMixin {
  late final reveal = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 155),
  );
  Timer? fallback;

  @override
  void initState() {
    super.initState();
    if (widget.launch.ready.isCompleted && widget.animation.isCompleted) {
      reveal.value = 1;
      return;
    }
    fallback = Timer(const Duration(milliseconds: 650), show);
    unawaited(widget.launch.ready.future.then((_) => show()));
  }

  void show() {
    if (!mounted || fallback == null) return;
    fallback!.cancel();
    fallback = null;
    reveal.forward();
  }

  @override
  void dispose() {
    fallback?.cancel();
    reveal.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: reveal,
    child: widget.child,
    builder: (context, child) {
      final animation = widget.animation;
      final closing = animation.status == AnimationStatus.reverse;
      final launch = widget.launch;
      final t = closing
          ? 1 - PlayerMotion.closing.transform(1 - animation.value)
          : DockOpening.sheet.transform(animation.value);
      final frame = Rect.lerp(
        closing ? launch.dock : launch.release,
        Offset.zero & MediaQuery.sizeOf(context),
        t,
      )!;
      final fade =
          Curves.easeInOut.transform(reveal.value) *
          const Interval(.08, .85, curve: Curves.easeOut).transform(t);
      return ClipRRect(
        clipper: PlayerBounds(frame, _corner(frame)),
        child: Stack(
          fit: StackFit.expand,
          children: [
            if (fade < 1)
              Positioned.fromRect(
                rect: frame,
                child: _Jacket(frame, launch.cover, launch.title),
              ),
            Transform.translate(
              key: const ValueKey('reading-surface'),
              offset: Offset(0, frame.top),
              child: IgnorePointer(
                ignoring: fade < .5,
                child: Opacity(
                  opacity: fade,
                  child: GlassFlight(
                    moving: animation.value < 1,
                    child: child!,
                  ),
                ),
              ),
            ),
          ],
        ),
      );
    },
  );
}
