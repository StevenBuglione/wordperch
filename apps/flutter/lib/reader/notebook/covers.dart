import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/notebook/journal.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/pane_stack.dart';
import '../artwork.dart';
import '../i18n/language.dart';
import '../library_session.dart';

class JournalCovers extends StatefulWidget {
  const JournalCovers(
    this.session,
    this.books, {
    required this.chosen,
    required this.choose,
    required this.open,
    super.key,
  });
  final LibrarySession session;
  final List<BookNotes> books;
  final int chosen;
  final ValueChanged<int> choose;
  final ValueChanged<BookNotes> open;

  @override
  State<JournalCovers> createState() => _JournalCoversState();
}

class _JournalCoversState extends State<JournalCovers> {
  static const wide = 208.0, gapped = 18.0, tall = wide * 1.5;
  PageController? pages;
  double fraction = 0;

  PageController _controller(double width) {
    final next = math.min(1, (wide + gapped) / width).toDouble();
    if (pages == null || (next - fraction).abs() > .001) {
      final old = pages;
      fraction = next;
      pages = PageController(
        viewportFraction: next,
        initialPage: widget.chosen,
      );
      if (old != null) {
        WidgetsBinding.instance.addPostFrameCallback((_) => old.dispose());
      }
    }
    return pages!;
  }

  @override
  void didUpdateWidget(JournalCovers old) {
    super.didUpdateWidget(old);
    final now = pages;
    if (now != null &&
        now.hasClients &&
        old.books.length != widget.books.length &&
        now.page?.round() != widget.chosen) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && now.hasClients) now.jumpToPage(widget.chosen);
      });
    }
  }

  @override
  void dispose() {
    pages?.dispose();
    super.dispose();
  }

  void _tap(int i) {
    if (i == widget.chosen) return widget.open(widget.books[i]);
    pages?.animateToPage(
      i,
      duration: motion(context, 420),
      curve: const Cubic(.3, .9, .25, 1),
    );
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final controller = _controller(box.maxWidth);
      return SizedBox(
        height: tall * 1.04 + 8,
        child: PageView.builder(
          controller: controller,
          clipBehavior: Clip.none,
          itemCount: widget.books.length,
          onPageChanged: (i) {
            Haptics.selection();
            widget.choose(i);
          },
          itemBuilder: (context, i) => AnimatedBuilder(
            animation: controller,
            builder: (context, child) => Center(
              child: Transform.scale(
                scale: math.max(.8, 1.04 - _away(controller, i) / 900),
                child: child,
              ),
            ),
            child: _cover(context, controller, i),
          ),
        ),
      );
    },
  );

  double _away(PageController pages, int i) {
    final at = pages.hasClients && pages.position.haveDimensions
        ? pages.page!
        : widget.chosen.toDouble();
    return (at - i).abs() * (wide + gapped);
  }

  Widget _cover(BuildContext context, PageController pages, int i) {
    final book = widget.books[i];
    final tone = Tones.of(context);
    final cover = AnimatedBuilder(
      animation: pages,
      builder: (context, child) {
        final shown = math.max(.45, 1 - _away(pages, i) / 420);
        return CustomPaint(
          painter: _CoverShade((tone == Tones.paper ? .34 : .62) * shown),
          child: Opacity(opacity: shown, child: child),
        );
      },
      child: ClipRRect(
        borderRadius: BorderRadius.circular(UiCorner.small),
        child: CoverImage(
          widget.session,
          book.book,
          width: wide,
          height: tall,
          fallback: PlainCover(book.title, wide),
        ),
      ),
    );
    return Press(
      context.words.pagesJournal(book.title),
      () => _tap(i),
      SizedBox(
        width: wide,
        height: tall,
        child: SharedPiece('journal:${book.book}', size: wide, child: cover),
      ),
      grow: false,
      radius: UiCorner.small,
    );
  }
}

class _CoverShade extends CustomPainter {
  const _CoverShade(this.strength);
  final double strength;

  @override
  void paint(Canvas canvas, Size size) {
    final cover = RRect.fromRectAndRadius(
      Offset.zero & size,
      const Radius.circular(UiCorner.small),
    );
    final shade = BoxShadow(
      color: Colors.black.withValues(alpha: strength),
      blurRadius: 46,
      spreadRadius: -12,
      offset: const Offset(0, 24),
    );
    canvas
      ..save()
      ..clipPath(
        Path()
          ..fillType = PathFillType.evenOdd
          ..addRect(cover.outerRect.inflate(120))
          ..addRRect(cover),
      )
      ..drawRRect(
        cover.shift(shade.offset).inflate(shade.spreadRadius),
        shade.toPaint(),
      )
      ..restore();
  }

  @override
  bool shouldRepaint(_CoverShade old) => old.strength != strength;
}
