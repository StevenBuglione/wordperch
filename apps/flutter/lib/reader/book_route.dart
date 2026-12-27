import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoPageRoute;
import 'package:material_ui/material_ui.dart';

import '../ui/faded_glass.dart';
import 'grown_from.dart';
import 'stays_put.dart';

class BookRoute extends CupertinoPageRoute<void> {
  BookRoute({
    required super.builder,
    required super.settings,
    required this.reduced,
    this.from,
  }) : super(allowSnapshotting: false);

  final bool reduced;
  final Growth? from;
  Rect? _source, _target;
  final _page = GlobalKey(), _screen = GlobalKey();
  @override
  Animation<double> createAnimation() =>
      super.createAnimation().drive(_BookProgress(this));

  @override
  Duration get transitionDuration =>
      reduced ? Duration.zero : const Duration(milliseconds: 390);

  @override
  Duration get reverseTransitionDuration =>
      reduced ? Duration.zero : const Duration(milliseconds: 315);

  @override
  Color? get barrierColor => null;

  ({double time, double shown}) _turn = (time: 1, shown: 1);

  @override
  bool didPop(void result) {
    final time = controller!.value;
    if (popGestureInProgress || time == 0 || time == 1) {
      return super.didPop(result);
    }
    _turn = (time: time, shown: _BookProgress.curve.transform(time));
    final goes = super.didPop(result);
    if (!reduced) {
      controller!.animateBack(0, duration: reverseTransitionDuration);
    }
    return goes;
  }

  @override
  bool canTransitionFrom(TransitionRoute<dynamic> previousRoute) => false;

  RectTween jacket(Rect? begin, Rect? end) {
    if (_source == null && animation?.status == AnimationStatus.forward) {
      _source = begin;
      _target = end;
    }
    return RectTween(begin: begin, end: end);
  }

  static Widget tools(BuildContext context, Widget child) {
    final route = ModalRoute.of(context);
    if (route is! BookRoute || route.reduced) return child;
    return FadedGlass.over(
      route.animation!.drive(
        CurveTween(curve: const Interval(.53, .94, curve: Curves.easeOut)),
      ),
      child,
    );
  }

  static Widget bar(BuildContext context, Widget child) {
    final route = ModalRoute.of(context);
    if (route is! BookRoute || route.reduced) return child;
    return StaysPut(
      route.animation!,
      page: route._page,
      screen: route._screen,
      child: child,
    );
  }

  @override
  Widget buildTransitions(
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) {
    final still = super.buildTransitions(
      context,
      kAlwaysCompleteAnimation,
      secondaryAnimation,
      child,
    );
    if (reduced) return still;
    final content = KeyedSubtree(key: _page, child: still);
    return KeyedSubtree(
      key: _screen,
      child: switch (from) {
        final from? => GrownFrom(from, animation, child: content),
        null => _fromCover(animation, content),
      },
    );
  }

  Widget _fromCover(Animation<double> animation, Widget content) {
    return AnimatedBuilder(
      animation: animation,
      child: content,
      builder: (context, body) {
        final start = _source, end = _target;
        final t = animation.value;
        if (start == null || end == null || end.isEmpty) {
          return Opacity(opacity: t, child: body);
        }
        final scale =
            1 + ((start.width / end.width).clamp(0.0, 1.0) - 1) * (1 - t);
        final offset =
            Offset.lerp(start.center, end.center, t)! - end.center * scale;
        return Stack(
          fit: StackFit.expand,
          children: [
            if (t > 0 && t < 1)
              ColoredBox(
                color: Colors.black.withValues(alpha: .4 * t * (1 - t)),
              ),
            Transform.translate(
              offset: offset,
              child: Transform.scale(
                alignment: Alignment.topLeft,
                scale: scale,
                child: ClipRRect(
                  clipBehavior: t == 1 ? Clip.none : Clip.antiAlias,
                  clipper: _BookFrame(end, t),
                  child: body,
                ),
              ),
            ),
          ],
        );
      },
    );
  }
}

class _BookProgress extends Animatable<double> {
  const _BookProgress(this.route);
  final BookRoute route;
  static const curve = Cubic(.25, .74, .22, 1);

  @override
  double transform(double t) {
    if (route.navigator?.userGestureInProgress ?? false) return t;
    if (route.isCurrent) return curve.transform(t);
    final turn = route._turn;
    final left = (t / turn.time).clamp(0.0, 1.0);
    return turn.shown * (1 - curve.transform(1 - left));
  }
}

class _BookFrame extends CustomClipper<RRect> {
  const _BookFrame(this.start, this.progress);
  final Rect start;
  final double progress;

  @override
  RRect getClip(Size size) {
    final viewport = Offset.zero & size;
    final spread = Curves.easeOutQuart.transform(progress);
    final sides = Rect.lerp(start, viewport, spread)!;
    final bounds = Rect.fromLTRB(
      sides.left,
      sides.top,
      sides.right,
      start.bottom + (viewport.bottom - start.bottom) * progress,
    );
    final corner = (32 * (1 - progress) * 10).clamp(0.0, 32.0);
    return RRect.fromRectAndRadius(bounds, Radius.circular(corner));
  }

  @override
  bool shouldReclip(_BookFrame old) =>
      start != old.start || progress != old.progress;
}
