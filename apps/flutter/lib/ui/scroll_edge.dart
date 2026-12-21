import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'glass_flight.dart';
import 'scroll_value.dart';
import 'tones.dart';

class ScrollEdge extends StatelessWidget {
  const ScrollEdge({
    super.key,
    required this.top,
    this.strength = 1,
    this.shade = .12,
    this.blur,
    this.topPlateau = .55,
  });

  final bool top;
  final double strength, shade;
  final double? blur;
  final double topPlateau;

  @override
  Widget build(BuildContext context) {
    if (strength <= 0) return const SizedBox.shrink();
    final tone = Tones.of(context);
    final solid =
        AccessScope.opaque(context) ||
        tone == Tones.contrast ||
        MediaQuery.highContrastOf(context);
    final sigma = blur ?? (top ? 14.0 : 8.0);
    final from = top ? Alignment.topCenter : Alignment.bottomCenter;
    final to = top ? Alignment.bottomCenter : Alignment.topCenter;

    Widget taper(Color color, double opacity, {BlendMode? blend}) =>
        DecoratedBox(
          decoration: BoxDecoration(
            backgroundBlendMode: blend,
            gradient: LinearGradient(
              begin: from,
              end: to,
              colors: [
                for (final weight in const [1.0, 1.0, .86, .23, 0.0])
                  color.withValues(alpha: weight * opacity * strength),
              ],
              stops: top
                  ? [
                      0,
                      topPlateau,
                      topPlateau + (1 - topPlateau) * .22,
                      topPlateau + (1 - topPlateau) * .69,
                      1,
                    ]
                  : const [0, .58, .78, .93, 1],
            ),
          ),
        );
    return IgnorePointer(
      child: ClipRect(
        child: Stack(
          fit: StackFit.expand,
          children: [
            if (!solid && !GlassFlight.of(context))
              BackdropFilter(
                filter: ui.ImageFilter.blur(
                  sigmaX: sigma,
                  sigmaY: sigma,
                  tileMode: TileMode.clamp,
                ),
                child: taper(Colors.white, 1, blend: BlendMode.dstIn),
              ),
            taper(tone.navigationCanvas, solid ? 1 : shade),
          ],
        ),
      ),
    );
  }
}

class StatusEdge extends StatelessWidget {
  const StatusEdge(this.scroll, {super.key});

  final ScrollController scroll;

  @override
  Widget build(BuildContext context) {
    final inset = MediaQuery.paddingOf(Navigator.of(context).context).top;
    return Positioned(
      left: 0,
      right: 0,
      top: -inset,
      height: inset + 8,
      child: ScrollValue<double>(
        source: scroll,
        read: () => scroll.positions.length == 1
            ? (scroll.offset / 52).clamp(0.0, 1.0)
            : 0,
        builder: (_, strength, _) => ScrollEdge(
          top: true,
          blur: 6,
          shade: .38,
          topPlateau: .48,
          strength: strength,
        ),
      ),
    );
  }
}
