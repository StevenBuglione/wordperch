import 'dart:async';
import 'dart:math' as math;
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../data/notes.dart';
import '../domain/print_layout.dart';
import '../domain/text_anchor.dart';
import '../kit.dart';
import '../ui/shown_picture.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'places.dart';
import 'reading_session.dart';

class PrintImage extends StatefulWidget {
  const PrintImage(
    this.reader,
    this.index,
    this.zoom,
    this.places,
    this.notes,
    this.highlight, {
    this.preview,
    this.initial,
    this.alignment = Alignment.center,
    super.key,
  });
  final ReadingSession reader;
  final int index;
  final Uint8List? initial;
  final Alignment alignment;
  final void Function(int, Uint8List)? preview;
  final double zoom;
  final Places places;
  final List<Annotation> notes;
  final Future<void> Function(int, ReadRange) highlight;
  @override
  State<PrintImage> createState() => _PrintImage();
}

class _PrintImage extends State<PrintImage> {
  int width = 0;
  late Future<Uint8List> image;
  List<PrintedWord> words = const [];
  int? first, last;
  PrintLayout get layout => widget.reader.print!;
  PrintedPage get page => layout.pages[widget.index];
  @override
  void initState() {
    super.initState();
    unawaited(loadWords());
  }

  Future<void> loadWords() async {
    if (!layout.hasText) return;
    try {
      final result = await widget.reader.images.words(widget.index, page.href);
      if (mounted) {
        setState(() {
          words = result;
        });
      }
    } on Object catch (_) {}
  }

  void choose(Offset at, Size size, bool start) {
    if (words.isEmpty) {
      if (start && !layout.comic) {
        toast(
          context,
          layout.hasText
              ? context.words.clientWordsArenTAvailableOnThisPage
              : context.words.clientScannedPagesSupportBookmarksOnly,
        );
        if (layout.hasText) unawaited(loadWords());
      }
      return;
    }
    final index = PrintedWord.closest(
      words,
      at.dx / size.width,
      at.dy / size.height,
    );
    setState(() {
      if (start) first = index;
      last = index;
    });
  }

  Future<void> confirm() async {
    if (first == null || last == null) return;
    final selection = PrintedWord.passage(words, first!, last!);
    final quote = PrintedWord.excerpt(words, first!, last!);
    final save = await showPanel<bool>(
      context,
      Builder(
        builder: (c) => Column(
          children: [
            text(quote, 17, lines: 5),
            gap(12),
            action(
              context.words.readerOriginalHighlight,
              Icons.border_color_outlined,
              () => Navigator.pop(c, true),
            ),
            TextButton(
              onPressed: () => Navigator.pop(c, false),
              child: Text(context.words.commonCancel),
            ),
          ],
        ),
      ),
    );
    if (!mounted) return;
    setState(() {
      first = last = null;
    });
    if (save == true) await widget.highlight(widget.index, selection);
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final size = Size(
        math.min(box.maxWidth, box.maxHeight * page.ratio),
        math.min(box.maxHeight, box.maxWidth / page.ratio),
      );
      final target = layout.widthFor(
        size.width * MediaQuery.devicePixelRatioOf(context) * widget.zoom,
      );
      if (width != target) {
        width = target;
        image = widget.reader.images.image(widget.index, target).then((data) {
          if (mounted && target == width) {
            widget.preview?.call(widget.index, data);
          }
          return data;
        });
      }
      void retry() {
        setState(() {
          width = 0;
        });
      }

      final title = context.words.readerOriginalPageOf(
        widget.index + 1,
        layout.pages.length,
      );
      final paper = layout.comic
          ? const Color(0xff222225)
          : const Color(0xffefece4);
      final waiting = ColoredBox(
        color: paper,
        child: Center(
          child: Semantics(
            label: context.words.commonLoading,
            child: text(
              title,
              16,
              color: layout.comic ? Colors.white70 : Colors.black54,
              phone: PhoneText.body,
            ),
          ),
        ),
      );
      return Align(
        alignment: widget.alignment,
        child: SizedBox.fromSize(
          size: size,
          child: Pending(
            image,
            (bytes) => GestureDetector(
              excludeFromSemantics: true,
              onLongPressStart: layout.comic
                  ? null
                  : (e) => choose(e.localPosition, size, true),
              onLongPressMoveUpdate: layout.comic
                  ? null
                  : (e) => choose(e.localPosition, size, false),
              onLongPressEnd: layout.comic ? null : (_) => confirm(),
              child: Stack(
                fit: StackFit.expand,
                children: [
                  Image(
                    image: shownPicture(
                      bytes,
                      Size(target.toDouble(), target / page.ratio),
                    ),
                    fit: BoxFit.fill,
                    key: ValueKey((widget.reader, widget.index)),
                    gaplessPlayback: true,
                    semanticLabel: title,
                    frameBuilder: (_, child, frame, _) =>
                        frame == null ? waiting : child,
                    errorBuilder: (_, _, _) => Notice(
                      context.words.clientCouldnTLoadThePage,
                      retry: retry,
                    ),
                  ),
                  IgnorePointer(
                    child: ListenableBuilder(
                      listenable: widget.places,
                      builder: (context, _) => CustomPaint(
                        painter: _Marks(
                          words,
                          [
                            for (final note in widget.notes)
                              if (note.href == page.href && note.anchoredHere)
                                (start: note.start, end: note.end),
                          ],
                          first == null || last == null
                              ? null
                              : PrintedWord.passage(words, first!, last!),
                          [
                            for (final mark in widget.places.items)
                              if (markDepth(
                                    layout,
                                    widget.index,
                                    words,
                                    mark.href,
                                    mark.offset,
                                  )
                                  case final double d)
                                d,
                          ],
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
            initial: widget.initial,
            waiting: waiting,
            retry: retry,
          ),
        ),
      );
    },
  );
}

class _Marks extends CustomPainter {
  _Marks(this.words, this.saved, this.selected, this.ribbons);
  final List<PrintedWord> words;
  final List<ReadRange> saved;
  final ReadRange? selected;
  final List<double> ribbons;
  @override
  void paint(Canvas canvas, Size size) {
    void draw(ReadRange range, Color color) {
      Rect? line;
      final paint = Paint()..color = color;
      for (final w in words) {
        if (w.end <= range.start || w.start >= range.end) continue;
        final rect = Rect.fromLTWH(
          w.x * size.width,
          w.y * size.height,
          w.width * size.width,
          w.height * size.height,
        );
        if (line != null &&
            (rect.center.dy - line.center.dy).abs() < rect.height * .5) {
          line = line.expandToInclude(rect);
        } else {
          if (line != null) canvas.drawRect(line, paint);
          line = rect;
        }
      }
      if (line != null) canvas.drawRect(line, paint);
    }

    for (final range in saved) {
      draw(range, const Color(0x8cffcf3f));
    }
    if (selected != null) draw(selected!, const Color(0x523d7bff));
    for (final depth in ribbons) {
      final x = size.width,
          y = (size.height * depth)
              .clamp(0.0, math.max(0.0, size.height - 14))
              .toDouble();
      canvas.drawPath(
        Path()
          ..moveTo(x, y)
          ..relativeLineTo(-22, 0)
          ..relativeLineTo(6, 7)
          ..relativeLineTo(-6, 7)
          ..lineTo(x, y + 14)
          ..close(),
        Paint()..color = const Color(0xffd9452b),
      );
    }
  }

  @override
  bool shouldRepaint(_Marks old) => true;
}
