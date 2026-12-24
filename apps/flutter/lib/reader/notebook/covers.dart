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
            Haptics.select();
            widget.choose(i);
          },
          itemBuilder: (context, i) => AnimatedBuilder(
            animation: controller,
            builder: (context, child) {
              final at = controller.position.haveDimensions
                  ? controller.page!
                  : widget.chosen.toDouble();
              final away = (at - i).abs() * (wide + gapped);
              return Center(
                child: Transform.scale(
                  scale: math.max(.8, 1.04 - away / 900),
                  child: Opacity(
                    opacity: math.max(.45, 1 - away / 420),
                    child: child,
                  ),
                ),
              );
            },
            child: _cover(context, i),
          ),
        ),
      );
    },
  );

  Widget _cover(BuildContext context, int i) {
    final book = widget.books[i];
    final tone = Tones.of(context);
    final cover = DecoratedBox(
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(UiCorner.small),
        boxShadow: [
          BoxShadow(
            color: Colors.black.withValues(
              alpha: tone == Tones.paper ? .34 : .62,
            ),
            blurRadius: 46,
            spreadRadius: -12,
            offset: const Offset(0, 24),
          ),
        ],
      ),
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
