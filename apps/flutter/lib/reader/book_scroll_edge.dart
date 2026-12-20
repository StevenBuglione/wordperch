import 'dart:ui' as ui;

import 'package:flutter/material.dart';

import '../kit.dart';

class BookScrollEdge extends StatelessWidget {
  const BookScrollEdge(
    this.scroll,
    this.title, {
    required this.inset,
    super.key,
  });
  final ScrollController scroll;
  final String title;
  final double inset;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final opaque =
        AccessScope.opaque(context) ||
        MediaQuery.highContrastOf(context) ||
        tone != Tones.phoneDark;
    return IgnorePointer(
      child: ExcludeSemantics(
        child: AnimatedBuilder(
          animation: scroll,
          child: Padding(
            padding: EdgeInsetsDirectional.only(
              start: 78,
              end: 136,
              top: inset,
            ),
            child: Align(
              alignment: Alignment.topCenter,
              child: SizedBox(
                height: 56,
                child: Center(
                  child: text(
                    title,
                    17,
                    bold: true,
                    tracking: -.3,
                    lines: 1,
                    align: TextAlign.center,
                  ),
                ),
              ),
            ),
          ),
          builder: (context, child) {
            final offset = scroll.hasClients ? scroll.offset : 0.0;
            if (offset <= 0) return const SizedBox.shrink();
            final edge = (offset / 68).clamp(0.0, 1.0);
            final show =
                ((offset - MediaQuery.sizeOf(context).height * .42) / 54).clamp(
                  0.0,
                  1.0,
                );
            final shade = edge * (.36 + show * .5);
            return Stack(
              fit: StackFit.expand,
              children: [
                if (!opaque)
                  for (final (extent, sigma) in [(60, 2.4), (48, 13.0)])
                    Positioned(
                      left: 0,
                      right: 0,
                      top: 0,
                      height: inset + extent,
                      child: ClipRect(
                        child: BackdropFilter(
                          filter: ui.ImageFilter.blur(
                            sigmaX: sigma * edge,
                            sigmaY: sigma * edge,
                          ),
                          child: const SizedBox.expand(),
                        ),
                      ),
                    ),
                DecoratedBox(
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [
                        tone.canvas.withValues(alpha: opaque ? 1 : shade),
                        tone.canvas.withValues(alpha: opaque ? 1 : shade * .94),
                        tone.canvas.withValues(alpha: opaque ? 1 : shade * .65),
                        tone.canvas.withValues(alpha: 0),
                      ],
                      stops: [0, .33, .61, opaque ? .75 : .91],
                    ),
                  ),
                  child: Opacity(opacity: show, child: child),
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}
