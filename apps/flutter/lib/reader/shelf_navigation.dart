import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import 'i18n/language.dart';

class ShelfNavigation extends StatefulWidget {
  const ShelfNavigation({
    required this.controller,
    required this.center,
    required this.child,
    super.key,
  });
  final ScrollController controller;
  final double center;
  final Widget child;

  @override
  State<ShelfNavigation> createState() => _ShelfNavigationState();
}

class _ShelfNavigationState extends State<ShelfNavigation> {
  bool before = false, after = false, scheduled = false;

  void update() {
    if (scheduled) return;
    scheduled = true;
    WidgetsBinding.instance.ensureVisualUpdate();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      scheduled = false;
      if (!mounted || !widget.controller.hasClients) return;
      final position = widget.controller.position;
      if (!position.hasContentDimensions) return;
      final back = position.extentBefore > .5;
      final forward = position.extentAfter > .5;
      if (before == back && after == forward) return;
      setState(() {
        before = back;
        after = forward;
      });
    });
  }

  void move(int direction) {
    final scroll = widget.controller;
    if (!scroll.hasClients) return;
    final target =
        (scroll.offset + direction * scroll.position.viewportDimension * .78)
            .clamp(0.0, scroll.position.maxScrollExtent);
    final duration = motion(context, 335);
    if (duration == Duration.zero) {
      scroll.jumpTo(target);
    } else {
      scroll.animateTo(target, duration: duration, curve: curve);
    }
  }

  @override
  Widget build(BuildContext context) {
    update();
    final tones = Tones.of(context);
    final rtl = Directionality.of(context) == TextDirection.rtl;
    Widget arrow(bool next, bool visible) {
      final right = next != rtl;
      return PositionedDirectional(
        top: widget.center - 22,
        start: next ? null : 12,
        end: next ? 12 : null,
        child: ExcludeFocus(
          excluding: !visible,
          child: IgnorePointer(
            ignoring: !visible,
            child: AnimatedOpacity(
              opacity: visible ? 1 : 0,
              duration: motion(context, 155),
              child: circle(
                right
                    ? context.words.clientScrollRight
                    : context.words.clientScrollLeft,
                next ? Icons.chevron_right : Icons.chevron_left,
                () => move(next ? 1 : -1),
                surface: pane(
                  fill: tones.raised.withValues(alpha: .82),
                  line: tones.ink.withValues(alpha: .16),
                ),
              ),
            ),
          ),
        ),
      );
    }

    return Stack(
      children: [
        NotificationListener<ScrollMetricsNotification>(
          onNotification: (event) {
            if (event.depth == 0) update();
            return false;
          },
          child: NotificationListener<ScrollNotification>(
            onNotification: (event) {
              if (event.depth == 0) update();
              return false;
            },
            child: widget.child,
          ),
        ),
        arrow(false, before),
        arrow(true, after),
      ],
    );
  }
}
