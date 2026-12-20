import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

import '../kit.dart';
import 'artwork.dart';
import 'library_session.dart';
import 'listening_dock.dart';
import 'listening_timeline.dart';
import 'portrait_dock.dart';

class PlayerLift extends StatefulWidget {
  const PlayerLift(
    this.session,
    this.item, {
    required this.open,
    required this.row,
    super.key,
  });

  final LibrarySession session;
  final ListeningItem item;
  final ValueChanged<Rect?> open;
  final Widget Function(bool) row;

  @override
  State<PlayerLift> createState() => _PlayerLift();
}

class _PlayerLift extends State<PlayerLift>
    with SingleTickerProviderStateMixin {
  late final rise = AnimationController.unbounded(vsync: this);
  Rect? origin;
  bool holding = false;
  double travel = 0;

  @override
  void dispose() {
    rise.dispose();
    super.dispose();
  }

  Rect window(double amount) {
    final start = origin!;
    final screen = MediaQuery.sizeOf(context);
    final spread = Curves.easeOutCubic.transform((amount / 300).clamp(0, 1));
    return Rect.fromLTRB(
      start.left * (1 - spread),
      start.top - amount,
      start.right + (screen.width - start.right) * spread,
      start.bottom + (screen.height - start.bottom) * spread,
    );
  }

  void begin(DragStartDetails details) {
    if (ModalRoute.isCurrentOf(context) != true) return;
    final box = context.findRenderObject()! as RenderBox;
    origin = box.localToGlobal(Offset.zero) & box.size;
    rise.stop();
    travel = rise.value;
    holding = true;
  }

  void drag(DragUpdateDetails event) {
    if (!holding) return;
    final limit = origin!.top;
    travel = (travel - event.delta.dy).clamp(0.0, math.max(0.0, limit));
    if (!MediaQuery.disableAnimationsOf(context)) rise.value = travel;
  }

  void finish([DragEndDetails? end]) {
    if (!holding) return;
    holding = false;
    final speed = end?.primaryVelocity ?? 0;
    if (end != null &&
        ModalRoute.isCurrentOf(context) == true &&
        (speed < -260 || (speed < 120 && travel >= 58))) {
      widget.open(rise.value == 0 ? null : window(rise.value));
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && !holding && ModalRoute.isCurrentOf(context) == true) {
          rise.value = 0;
        }
      });
    } else {
      rise.animateTo(
        0,
        duration: motion(context, 245),
        curve: Curves.easeOutCubic,
      );
    }
  }

  @override
  Widget build(BuildContext context) => GestureDetector(
    excludeFromSemantics: true,
    behavior: HitTestBehavior.opaque,
    dragStartBehavior: DragStartBehavior.down,
    onVerticalDragStart: begin,
    onVerticalDragUpdate: drag,
    onVerticalDragEnd: finish,
    onVerticalDragCancel: finish,
    child: Listener(
      behavior: HitTestBehavior.opaque,
      onPointerCancel: (_) => finish(),
      child: SizedBox(
        height: PortraitDock.height,
        child: AnimatedBuilder(
          animation: rise,
          builder: (context, _) {
            final up = rise.value;
            if (up == 0 || origin == null) {
              return GlassSurface(overArtwork: true, child: widget.row(false));
            }
            final frame = window(up);
            return Stack(
              clipBehavior: Clip.none,
              children: [
                Positioned(
                  left: frame.left - origin!.left,
                  top: -up,
                  width: frame.width,
                  height: frame.height,
                  child: IgnorePointer(
                    child: _LiftedPlayer(
                      widget.session,
                      widget.item,
                      frame: frame,
                      child: widget.row(true),
                    ),
                  ),
                ),
              ],
            );
          },
        ),
      ),
    ),
  );
}

class _LiftedPlayer extends StatelessWidget {
  const _LiftedPlayer(
    this.session,
    this.item, {
    required this.frame,
    required this.child,
  });
  final LibrarySession session;
  final ListeningItem item;
  final Rect frame;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final screen = MediaQuery.sizeOf(context);
    final room = frame.height - PortraitDock.height;
    final grow = Curves.easeInOut.transform(((room - 54) / 176).clamp(0, 1));
    final reveal = Curves.easeInOut.transform((room / 300).clamp(0, 1));
    final insets = MediaQuery.viewPaddingOf(context);
    final max = math.min(screen.height * .48, (screen.width - 44) * 1.06);
    final y = 6.5 + grow * math.min(insets.top + 46, room * .15);
    final available = room - grow * insets.bottom;
    final height = math.min(
      max * (item.player.playing ? 1 : .91),
      math.min(35 + room * .56, math.max(35.0, available - y - 6)),
    );
    final start = Directionality.of(context) == TextDirection.rtl
        ? frame.width - 37
        : 13.0;
    final width = height * (.675 + .029 * grow);
    final offset = (frame.width - width) / 2;
    final grip = ((y - 22) / 13).clamp(0.0, 1.0);
    final baseline = math.min(available, y + height + 22);
    final timeline = Curves.easeInOut.transform(
      ((room - baseline - insets.bottom - 50) / 64).clamp(0, 1),
    );
    return GlassSurface(
      radius: 24 + grow * 14,
      overArtwork: true,
      child: Stack(
        children: [
          Positioned(
            top: 0,
            left: (frame.width - screen.width) / 2,
            width: screen.width,
            height: screen.height,
            child: Opacity(
              opacity: reveal,
              child: BookLight(
                session,
                item.book,
                dim: .09,
                immersive: true,
                const SizedBox.expand(),
              ),
            ),
          ),
          Positioned(top: baseline, left: 0, right: 0, child: child),
          if (timeline > 0)
            Positioned(
              top: baseline + PortraitDock.height + 6,
              left: 30,
              right: 30,
              child: Opacity(
                opacity: timeline,
                child: ListeningTimeline(
                  item.player,
                  height: 44,
                  portrait: true,
                ),
              ),
            ),
          if (grip > 0)
            Positioned(
              top: math.max(10, y - 26),
              left: (frame.width - 60) / 2,
              width: 60,
              height: 5,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: Colors.white.withValues(alpha: .42 * grip),
                  borderRadius: BorderRadius.circular(9),
                ),
              ),
            ),
          Positioned(
            top: y,
            left: start + (offset - start) * grow,
            height: height,
            width: width,
            child: Hero(
              tag: ('listening', item.book.id),
              child: FittedBox(
                fit: BoxFit.fill,
                child: BookCover(session, item.book, max, lifted: true),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
