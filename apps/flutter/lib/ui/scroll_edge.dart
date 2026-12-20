import 'dart:ui' as ui;

import 'package:flutter/material.dart';

import 'access_scope.dart';
import 'tones.dart';

class ScrollEdge extends StatelessWidget {
  const ScrollEdge({
    super.key,
    required this.top,
    this.strength = 1,
    this.shade = .12,
  });

  final bool top;
  final double strength, shade;

  @override
  Widget build(BuildContext context) {
    if (strength <= 0) return const SizedBox.shrink();
    final tone = Tones.of(context);
    final solid =
        AccessScope.opaque(context) ||
        tone == Tones.contrast ||
        MediaQuery.highContrastOf(context);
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
                  ? const [0, .55, .65, .86, 1]
                  : const [0, .58, .78, .93, 1],
            ),
          ),
        );
    return IgnorePointer(
      child: ClipRect(
        child: Stack(
          fit: StackFit.expand,
          children: [
            if (!solid)
              BackdropFilter(
                filter: ui.ImageFilter.blur(
                  sigmaX: top ? 14 : 8,
                  sigmaY: top ? 14 : 8,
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
      height: inset + 34,
      child: AnimatedBuilder(
        animation: scroll,
        builder: (_, _) => ScrollEdge(
          top: true,
          strength: scroll.positions.length == 1
              ? (scroll.offset / 52).clamp(0.0, 1.0)
              : 0,
        ),
      ),
    );
  }
}
