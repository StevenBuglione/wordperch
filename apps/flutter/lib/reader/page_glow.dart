import 'package:flutter/widgets.dart';

import '../ui/paper_glow.dart';
import '../ui/scroll_value.dart';
import '../ui/tones.dart';
import 'composer/book_tint.dart';
import 'library_session.dart';

class PageGlow extends StatelessWidget {
  const PageGlow(this.session, this.book, {this.scroll, super.key});
  final LibrarySession session;
  final String book;
  final ScrollController? scroll;

  @override
  Widget build(BuildContext context) {
    final glow = RepaintBoundary(
      child: Stack(
        fit: StackFit.expand,
        children: [
          BookTint(session, book, (_, colors) => PaperGlow(colors)),
          PageFall(Tones.of(context).canvas),
        ],
      ),
    );
    final scroll = this.scroll;
    if (scroll == null) return glow;
    return ScrollValue<double>(
      source: scroll,
      read: () =>
          scroll.positions.length == 1 && scroll.position.hasContentDimensions
          ? -scroll.position.extentBefore
          : 0,
      child: glow,
      builder: (_, dy, child) =>
          Transform.translate(offset: Offset(0, dy), child: child),
    );
  }
}

class PageFall extends StatelessWidget {
  const PageFall(this.canvas, {this.reach = .5, super.key});
  final Color canvas;
  final double reach;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      gradient: LinearGradient(
        begin: Alignment.topCenter,
        end: Alignment.bottomCenter,
        stops: [0, reach * .45, reach],
        colors: [
          canvas.withValues(alpha: .18),
          canvas.withValues(alpha: .5),
          canvas,
        ],
      ),
    ),
  );
}
