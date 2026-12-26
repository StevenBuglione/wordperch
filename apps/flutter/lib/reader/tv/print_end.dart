import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../artwork.dart';
import '../front/couch/lit.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../reading_session.dart';
import 'go.dart';
import 'side.dart';

class TvPrintEnd extends StatefulWidget {
  const TvPrintEnd(
    this.session,
    this.book,
    this.r, {
    required this.back,
    required this.close,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  final VoidCallback back;
  final Future<void> Function({CatalogBook? next}) close;

  @override
  State<TvPrintEnd> createState() => _TvPrintEndState();
}

class _TvPrintEndState extends State<TvPrintEnd> {
  late final _next = widget.r.images.next(widget.book.id);
  int _at = 0;

  static final _confirm = {
    LogicalKeyboardKey.select,
    LogicalKeyboardKey.enter,
    LogicalKeyboardKey.numpadEnter,
    LogicalKeyboardKey.gameButtonA,
    LogicalKeyboardKey.mediaPlay,
    LogicalKeyboardKey.mediaPlayPause,
  };

  KeyEventResult _key(KeyEvent event, List<VoidCallback> acts) {
    final key = event.logicalKey;
    if (key == LogicalKeyboardKey.goBack) return KeyEventResult.ignored;
    if (event is! KeyDownEvent) return KeyEventResult.handled;
    if (key == LogicalKeyboardKey.escape) {
      widget.back();
    } else if (_confirm.contains(key)) {
      acts[_at.clamp(0, acts.length - 1)]();
    } else {
      final rtl = Directionality.of(context) == TextDirection.rtl;
      final by = switch (key) {
        LogicalKeyboardKey.arrowRight => rtl ? -1 : 1,
        LogicalKeyboardKey.arrowLeft => rtl ? 1 : -1,
        _ => 0,
      };
      setState(() => _at = (_at + by).clamp(0, acts.length - 1));
    }
    return KeyEventResult.handled;
  }

  String? _missing(ReaderStrings words, List<int> skipped) => switch (skipped) {
    [] => null,
    [final one] => words.readerComicSkippedOne(one),
    [final one, final two] => words.readerComicSkippedList(one, two),
    [final first, ..., final last] => words.readerComicSkippedRun(first, last),
  };

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: _next,
    builder: (context, found) {
      final words = context.words, next = found.data?.book;
      final looking = found.connectionState != ConnectionState.done;
      final failed = found.hasError;
      final book = next ?? widget.book;
      final lines = [
        if (next != null) ?_missing(words, found.data!.skipped),
        if (next == null && !looking && !failed) words.readerComicLastIssue,
      ];
      final choices = <(String, VoidCallback)>[
        if (next != null)
          (words.readerComicReadNext, () => widget.close(next: next)),
        (words.commonDone, widget.close),
      ];
      return ToneScope(
        Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
        child: Focus(
          autofocus: true,
          onKeyEvent: (_, event) =>
              _key(event, [for (final (_, run) in choices) run]),
          child: Stack(
            fit: StackFit.expand,
            children: [
              const ColoredBox(color: Colors.black),
              BookSky(widget.session, book),
              Positioned(
                left: TvSide.edge,
                top: 0,
                bottom: 0,
                width: TvSide.words,
                child: AnimatedOpacity(
                  opacity: looking ? 0 : 1,
                  duration: motion(context, 320),
                  child: _words(
                    next == null
                        ? words.readerComicEnd
                        : words.readerComicNextIssue,
                    book.title,
                    lines,
                    choices,
                  ),
                ),
              ),
              Align(
                alignment: Alignment.centerRight,
                child: Padding(
                  padding: const EdgeInsets.only(right: TvSide.edge),
                  child: AnimatedOpacity(
                    opacity: looking ? 0 : 1,
                    duration: motion(context, 320),
                    child: BookCover(
                      widget.session,
                      book,
                      680,
                      lifted: true,
                      alignment: Alignment.centerRight,
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      );
    },
  );

  Widget _words(
    String label,
    String title,
    List<String> lines,
    List<(String, VoidCallback)> choices,
  ) => MediaQuery.withClampedTextScaling(
    maxScaleFactor: 1.5,
    child: FittedBox(
      fit: BoxFit.scaleDown,
      alignment: AlignmentDirectional.centerStart,
      child: SizedBox(
        width: TvSide.words,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Semantics(
              header: true,
              liveRegion: true,
              label: '$label, $title',
              excludeSemantics: true,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(label, 31, color: white.withValues(alpha: .84)),
                  gap(12),
                  text(
                    title,
                    title.length > 46 ? 68 : 88,
                    book: true,
                    weight: FontWeight.w500,
                    tracking: -1.2,
                    height: 1.12,
                    lines: 3,
                  ),
                ],
              ),
            ),
            for (final line in lines) ...[
              gap(20),
              text(line, 29, color: white.withValues(alpha: .84), lines: 2),
            ],
            gap(46),
            FittedBox(
              fit: BoxFit.scaleDown,
              child: Row(
                spacing: 22,
                children: [
                  for (final (i, (name, run)) in choices.indexed)
                    TvGo(name, lit: i == _at, run: run),
                ],
              ),
            ),
          ],
        ),
      ),
    ),
  );
}
