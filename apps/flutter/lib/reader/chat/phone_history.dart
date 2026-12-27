import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/hand_speed.dart';
import '../i18n/language.dart';

class PhoneHistory extends StatefulWidget {
  const PhoneHistory({
    required this.open,
    required this.close,
    required this.width,
    required this.child,
    super.key,
  });
  final bool open;
  final double width;
  final VoidCallback close;
  final Widget child;

  @override
  State<PhoneHistory> createState() => _PhoneHistoryState();
}

class _PhoneHistoryState extends State<PhoneHistory>
    with SingleTickerProviderStateMixin {
  final portal = OverlayPortalController()..show();
  bool cancelled = false;
  late final slide = AnimationController(vsync: this);
  bool started = false;

  @override
  void dispose() {
    slide.dispose();
    super.dispose();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (!started || MediaQuery.disableAnimationsOf(context)) settle();
    started = true;
  }

  @override
  void didUpdateWidget(PhoneHistory oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.open != widget.open || oldWidget.width != widget.width) {
      settle();
    }
  }

  void settle() {
    final to = widget.open ? 1.0 : 0.0;
    final distance = (slide.value - to).abs();
    unawaited(
      slide.animateTo(
        to,
        duration: motion(context, (285 * distance).round()),
        curve: curve,
      ),
    );
  }

  void release(DragEndDetails end) {
    if (cancelled) return settle();
    final speed = end.primaryVelocity ?? 0;
    if (widget.open && (speed < -490 || speed <= 300 && slide.value < .62)) {
      widget.close();
    } else {
      settle();
    }
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: slide,
      child: OverlayPortal(
        controller: portal,
        overlayChildBuilder: buildDrawer,
      ),
      builder: (_, drawer) =>
          widget.open || slide.value > 0 ? drawer! : const SizedBox.shrink(),
    );
  }

  Widget buildDrawer(BuildContext context) {
    final reduced = MediaQuery.disableAnimationsOf(context);
    return AnimatedBuilder(
      animation: slide,
      child: Listener(
        onPointerCancel: (_) => cancelled = true,
        child: HandDetector(
          behavior: HitTestBehavior.opaque,
          onHorizontalDragStart: (_) {
            cancelled = false;
            slide.stop();
          },
          onHorizontalDragUpdate: (drag) =>
              slide.value += drag.delta.dx / widget.width,
          onHorizontalDragEnd: release,
          onHorizontalDragCancel: settle,
          child: widget.child,
        ),
      ),
      builder: (c, child) {
        return IgnorePointer(
          ignoring: !widget.open,
          child: ExcludeSemantics(
            excluding: !widget.open,
            child: Stack(
              fit: StackFit.expand,
              children: [
                ModalBarrier(
                  color: Colors.black.withValues(alpha: .46 * slide.value),
                  onDismiss: widget.close,
                  semanticsLabel: c.words.commonClose,
                ),
                Align(
                  alignment: Alignment.centerLeft,
                  child: FractionalTranslation(
                    translation: Offset(reduced ? 0 : slide.value - 1, 0),
                    child: child,
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}
