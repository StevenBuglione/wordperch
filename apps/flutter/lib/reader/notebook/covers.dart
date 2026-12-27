import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/notebook/journal.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/pane_stack.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../phone_chrome.dart';
import 'page_cover.dart';

class JournalCovers extends StatefulWidget {
  const JournalCovers(
    this.session,
    this.books, {
    required this.chosen,
    required this.choose,
    required this.open,
    this.wide = large,
    super.key,
  });
  final LibrarySession session;
  final List<BookNotes> books;
  final int chosen;
  final ValueChanged<int> choose;
  final ValueChanged<BookNotes> open;
  final double wide;

  static const large = 208.0, gapped = 18.0, small = .8;
  static double height(double wide) => wide * 1.5 * 1.04 + 8;

  @override
  State<JournalCovers> createState() => _JournalCoversState();
}

class _JournalCoversState extends State<JournalCovers> {
  static const gapped = JournalCovers.gapped;
  double get wide => widget.wide;
  double get tall => wide * 1.5;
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
    unawaited(
      pages?.glideToPage(
        i,
        motion(context, 420),
        along: const Cubic(.3, .9, .25, 1),
      ),
    );
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final controller = _controller(box.maxWidth);
      return SizedBox(
        height: JournalCovers.height(wide),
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
                scale: math.max(
                  JournalCovers.small,
                  1.04 - _away(controller, i) / 900,
                ),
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
    Widget shaded(Widget cover) => AnimatedBuilder(
      animation: pages,
      builder: (context, child) {
        final shown = math.max(.45, 1 - _away(pages, i) / 420);
        return CustomPaint(
          painter: _CoverShade((tone == Tones.paper ? .34 : .62) * shown),
          child: Opacity(opacity: shown, child: child),
        );
      },
      child: cover,
    );
    return Press(
      context.words.pagesJournal(book.title),
      () => _tap(i),
      SizedBox(
        width: wide,
        height: tall,
        child: SharedPiece(
          'journal:${book.book}',
          size: wide,
          child: PageCover(
            widget.session,
            book.book,
            book.title,
            wide,
            frame: shaded,
          ),
        ),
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

class CoversBeside extends StatelessWidget {
  const CoversBeside(this.covers, {required this.child, super.key});
  final JournalCovers covers;
  final Widget child;

  static const across = 128.0;

  static const least = 300.0;

  @override
  Widget build(BuildContext context) =>
      LayoutBuilder(builder: (context, box) => _row(context, box.maxWidth));

  Widget _row(BuildContext context, double width) {
    final edge = PhoneChrome.backgroundOf(context).left;
    const middle = UiEdge.page + across / 2;
    const step = across + JournalCovers.gapped;
    const pair = middle + step + across * JournalCovers.small / 2;
    final letters = MediaQuery.textScalerOf(context).scale(16) / 16;
    final next =
        covers.books.length > 1 && width - pair - 46 >= least * letters;
    final end = next ? pair : middle + across * 1.04 / 2;
    return Row(
      children: [
        SizedBox(
          width: end + 26,
          height: JournalCovers.height(across),
          child: Stack(
            clipBehavior: Clip.none,
            children: [
              Positioned(
                left: -edge,
                width: edge + end + 10,
                top: 0,
                bottom: 0,
                child: ClipRect(
                  clipper: const _RightEdge(),
                  child: OverflowBox(
                    alignment: Alignment.centerLeft,
                    minWidth: 2 * (edge + middle),
                    maxWidth: 2 * (edge + middle),
                    child: covers,
                  ),
                ),
              ),
            ],
          ),
        ),
        Expanded(child: child),
      ],
    );
  }
}

class _RightEdge extends CustomClipper<Rect> {
  const _RightEdge();

  @override
  Rect getClip(Size size) =>
      Rect.fromLTRB(-size.width, -size.height, size.width, size.height * 2);

  @override
  bool shouldReclip(_RightEdge old) => false;
}
