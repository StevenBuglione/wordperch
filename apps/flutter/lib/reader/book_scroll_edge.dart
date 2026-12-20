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
  const BookScrollEdge.behindToolbar(
    this.scroll, {
    required this.inset,
    super.key,
  }) : title = null;

  final ScrollController scroll;
  final String? title;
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
          child: title == null
              ? null
              : Padding(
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
                          title!,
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
            final compact = title == null ? 0.0 : show;
            final shade = edge * (title == null ? .68 : .36 + compact * .59);
            final toolbar = shade * (.65 + compact * .29);
            return Stack(
              fit: StackFit.expand,
              children: [
                if (!opaque)
                  for (final (extent, sigma) in [
                    (78 + 10 * compact, 2.6),
                    (62 + 26 * compact, 13 + 5 * compact),
                  ])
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
                          child: const DecoratedBox(
                            decoration: BoxDecoration(
                              backgroundBlendMode: BlendMode.dstIn,
                              gradient: LinearGradient(
                                begin: Alignment.topCenter,
                                end: Alignment.bottomCenter,
                                colors: [
                                  Colors.black,
                                  Colors.black,
                                  Colors.transparent,
                                ],
                                stops: [0, .68, 1],
                              ),
                            ),
                          ),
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
                        tone.canvas.withValues(alpha: opaque ? 1 : toolbar),
                        tone.canvas.withValues(alpha: 0),
                      ],
                      stops: [
                        0,
                        .33,
                        opaque ? .61 : .61 + compact * .08,
                        opaque ? .75 : .91 + compact * .05,
                      ],
                    ),
                  ),
                  child: child == null
                      ? null
                      : Opacity(opacity: show, child: child),
                ),
              ],
            );
          },
        ),
      ),
    );
  }
}
