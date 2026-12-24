import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../kit.dart';
import '../ui/faded_picture.dart';
import 'player_motion.dart';
import 'reading_spot.dart';

class ReadingLaunch {
  const ReadingLaunch(this.dock, this.release, this.spot);
  final Rect dock, release;
  final ReadingSpot spot;
}

class ReadingLift extends StatefulWidget {
  const ReadingLift({
    required this.open,
    required this.dismiss,
    required this.spot,
    required this.preview,
    required this.child,
    super.key,
  });
  final ValueChanged<ReadingLaunch> open;
  final VoidCallback dismiss;
  final ReadingSpot spot;
  final Widget preview, child;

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
            widget.spot,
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
          final frame = DockOpening.lift(
            start,
            MediaQuery.sizeOf(Navigator.of(context).context),
            up,
          );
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
                    child: ReadingGlimpse(
                      widget.spot,
                      widget.preview,
                      frame: frame,
                    ),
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

class ReadingGlimpse extends StatelessWidget {
  const ReadingGlimpse(
    this.spot,
    this.preview, {
    required this.frame,
    this.corner,
    this.shown = 1,
    this.glass = 1,
    super.key,
  });
  final double shown, glass;
  final ReadingSpot spot;
  final Widget preview;
  final Rect frame;
  final double? corner;

  @override
  Widget build(BuildContext context) {
    final viewport = MediaQuery.of(Navigator.of(context).context);
    final screen = viewport.size;
    return ClipRRect(
      borderRadius: BorderRadius.circular(corner ?? _corner(frame)),
      child: OverflowBox(
        alignment: Alignment.topCenter,
        minWidth: screen.width,
        maxWidth: screen.width,
        minHeight: screen.height,
        maxHeight: screen.height,
        child: Transform.translate(
          offset: Offset(0, _inset(spot, frame, viewport)),
          child: MediaQuery(
            data: viewport,
            child: FadedPicture(shown, child: GlassFade(glass, child: preview)),
          ),
        ),
      ),
    );
  }
}

double _corner(Rect frame) =>
    math.min(frame.top * .22, math.min(38, frame.height / 2));

double _inset(ReadingSpot spot, Rect frame, MediaQueryData viewport) {
  final height = viewport.size.height;
  final safe = viewport.padding;
  final anchor = spot.way == ReadingWay.focus
      ? (height + safe.top - safe.bottom) / 2
      : safe.top;
  return (frame.height / height - 1) * anchor;
}

class ReadingSheet extends StatelessWidget {
  const ReadingSheet(this.launch, this.animation, this.child, {super.key});
  final ReadingLaunch launch;
  final Animation<double> animation;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final closing = animation.status == AnimationStatus.reverse;
    final t = closing
        ? 1 - PlayerMotion.closing.transform(1 - animation.value)
        : DockOpening.sheet.transform(animation.value);
    final viewport = MediaQuery.of(context);
    final screen = viewport.size;
    final frame = Rect.lerp(
      closing ? launch.dock : launch.release,
      Offset.zero & screen,
      t,
    )!;
    return ClipRRect(
      clipper: PlayerBounds(frame, _corner(frame)),
      child: Transform.translate(
        key: const ValueKey('reading-surface'),
        offset: Offset(0, frame.top + _inset(launch.spot, frame, viewport)),
        child: child,
      ),
    );
  }
}
