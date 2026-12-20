import 'package:flutter/material.dart';

import '../kit.dart';
import '../ui/scroll_edge.dart';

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
    final start = MediaQuery.sizeOf(context).height * .42;
    return IgnorePointer(
      child: ExcludeSemantics(
        child: AnimatedBuilder(
          animation: scroll,
          child: title == null
              ? null
              : Padding(
                  padding: EdgeInsetsDirectional.only(
                    start: 124,
                    end: 124,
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
            final progress = (offset / 68).clamp(0.0, 1.0);
            final compact = title == null
                ? 0.0
                : ((offset - start) / 54).clamp(0.0, 1.0);
            return Stack(
              fit: StackFit.expand,
              children: [
                ScrollEdge(
                  top: true,
                  strength: progress,
                  shade: .12 + compact * .58,
                ),
                if (child != null) Opacity(opacity: compact, child: child),
              ],
            );
          },
        ),
      ),
    );
  }
}
