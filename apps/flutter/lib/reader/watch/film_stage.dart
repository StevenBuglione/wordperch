import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../ui/faded_glass.dart';
import '../portrait_dock.dart';
import 'film_route.dart';
import 'film_seat.dart';

class FilmStage extends StatelessWidget {
  const FilmStage({
    required this.shape,
    required this.picture,
    required this.still,
    required this.touch,
    required this.over,
    super.key,
  });
  final double shape;
  final Widget picture, still;
  final Widget touch;
  final List<Widget> over;

  static const _ground = Interval(0, FilmRoute.covered);
  static const _controls = Interval(FilmRoute.covered, 1);

  static Rect full(Size screen, double shape) => Alignment.center.inscribe(
    applyBoxFit(BoxFit.contain, Size(shape, 1), screen).destination,
    Offset.zero & screen,
  );

  static double travel(BuildContext context, double shape) {
    final screen = MediaQuery.sizeOf(context);
    final to = FilmRoute.of(context)?.seats.place ?? _low(context, screen);
    return to.center.dy - full(screen, shape).center.dy;
  }

  static Rect _low(BuildContext context, Size screen) {
    final size = FilmFrame.tall(PortraitDock.seat.height);
    final floor = PortraitDock.floor(MediaQuery.paddingOf(context).bottom);
    return Rect.fromCenter(
      center: Offset(
        screen.width / 2,
        screen.height - floor - PortraitDock.expanded + PortraitDock.height / 2,
      ),
      width: size.width,
      height: size.height,
    );
  }

  @override
  Widget build(BuildContext context) {
    final route = FilmRoute.of(context);
    final screen = MediaQuery.sizeOf(context);
    final full = FilmStage.full(screen, shape);
    return AnimatedBuilder(
      animation: route?.animation ?? kAlwaysCompleteAnimation,
      builder: (context, _) {
        final flies = route != null && route.flies;
        final shown = flies ? route.animation!.value.clamp(0.0, 1.0) : 1.0;
        final seat = shown < 1 ? route!.seat : null;
        final place = shown == 1
            ? full
            : Rect.lerp(seat ?? _low(context, screen), full, shown)!;
        final corner =
            math.min(place.height, FilmFrame.tall(56).height) *
            FilmFrame.corner *
            (1 - shown);
        return Stack(
          fit: StackFit.expand,
          children: [
            BesideGlass(
              Stack(
                fit: StackFit.expand,
                children: [
                  ColoredBox(
                    color: Colors.black.withValues(
                      alpha: _ground.transform(shown),
                    ),
                  ),
                  Positioned.fromRect(
                    rect: place,
                    child: Opacity(
                      opacity: shown < 1 && seat == null ? shown : 1,
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(corner),
                        child: Stack(
                          fit: StackFit.expand,
                          children: [
                            picture,
                            if (shown < 1 && route!.stills)
                              Opacity(opacity: 1 - shown, child: still),
                          ],
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
            touch,
            FadedGlass(
              _controls.transform(shown),
              child: Stack(fit: StackFit.expand, children: over),
            ),
          ],
        );
      },
    );
  }
}
