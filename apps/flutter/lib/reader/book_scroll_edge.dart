import 'package:flutter/material.dart';

import '../kit.dart';

class BookScrollEdge extends StatelessWidget {
  const BookScrollEdge(this.scroll, this.title, {super.key});
  final ScrollController scroll;
  final String title;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final opaque =
        AccessScope.opaque(context) || MediaQuery.highContrastOf(context);
    return IgnorePointer(
      child: ExcludeSemantics(
        child: AnimatedBuilder(
          animation: scroll,
          child: Padding(
            padding: const EdgeInsetsDirectional.only(start: 72, end: 136),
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
          builder: (context, child) {
            final offset = scroll.hasClients ? scroll.offset : 0.0;
            if (offset <= 0) return const SizedBox.shrink();
            final edge = (offset / 68).clamp(0.0, 1.0);
            final show =
                ((offset - MediaQuery.sizeOf(context).height * .42) / 54).clamp(
                  0.0,
                  1.0,
                );
            return DecoratedBox(
              decoration: BoxDecoration(
                gradient: LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: [
                    tone.canvas.withValues(alpha: opaque ? 1 : edge),
                    tone.canvas.withValues(alpha: opaque ? 1 : edge * .97),
                    tone.canvas.withValues(alpha: edge * .55),
                    tone.canvas.withValues(alpha: 0),
                  ],
                  stops: [0, .54, opaque ? .55 : .74, opaque ? .56 : 1],
                ),
              ),
              child: Align(
                alignment: Alignment.topCenter,
                child: SizedBox(
                  height: 56,
                  child: Opacity(opacity: show, child: child),
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}
