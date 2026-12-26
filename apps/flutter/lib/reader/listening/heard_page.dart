import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../artwork.dart' show BookLight;
import '../components.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../listen_menu.dart';
import '../listening_controls.dart';
import '../listening_layout.dart';
import '../page_room.dart';
import '../themes/listen.dart';
import '../tv/heard.dart';
import 'heard_book.dart';
import 'heard_chapters.dart';
import 'heard_corners.dart';
import 'heard_cover.dart';
import 'heard_jacket.dart';
import 'heard_words.dart';

class HeardPage extends StatefulWidget {
  const HeardPage(this.session, this.book, {required this.close, super.key});
  final LibrarySession session;
  final HeardBook book;
  final VoidCallback close;

  @override
  State<HeardPage> createState() => _HeardPageState();
}

class _HeardPageState extends State<HeardPage> {
  late final _jacket = heardJacket(widget.session, widget.book);
  HeardBook get book => widget.book;

  static const _ceiling = .25, _column = 455.0;
  static const _wrapped = (19 + 15 + 15) * 1.26;

  VoidCallback? get _chapters => book.chapters.length < 2
      ? null
      : () => unawaited(showHeardChapters(context, book));

  @override
  Widget build(BuildContext context) =>
      Material(type: MaterialType.transparency, child: _page(context));

  Widget _page(BuildContext context) {
    if (displayOf(context).couch) {
      return TvHeard(widget.session, book, _jacket, close: widget.close);
    }
    return ListenableBuilder(
      listenable: book,
      builder: (context, _) => CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.mediaPlayPause): book.toggle,
          const SingleActivator(LogicalKeyboardKey.space): book.toggle,
          for (final (key, sign) in const [
            (LogicalKeyboardKey.mediaTrackPrevious, -1),
            (LogicalKeyboardKey.arrowLeft, -1),
            (LogicalKeyboardKey.mediaTrackNext, 1),
            (LogicalKeyboardKey.arrowRight, 1),
          ])
            SingleActivator(key): () => book.skip(sign),
          const SingleActivator(LogicalKeyboardKey.escape): widget.close,
        },
        child: Focus(autofocus: true, child: _lit(context)),
      ),
    );
  }

  Widget _lit(BuildContext context) {
    final stage = SafeArea(child: LayoutBuilder(builder: _stage));
    final contrast =
        Tones.of(context) == Tones.contrast ||
        MediaQuery.highContrastOf(context);
    if (!pageMeetsEdges(context)) {
      return BookLight(
        widget.session,
        _jacket,
        dim: .09,
        immersive: true,
        playing: book.playing,
        ceiling: _ceiling,
        Stack(
          fit: StackFit.expand,
          children: [HeardCloth(widget.session, _jacket), stage],
        ),
      );
    }
    return ToneScope(
      contrast ? Tones.contrast : Tones.phoneDark,
      child: ListenTheme(
        widget.session,
        _jacket,
        () => StyleScope.of(context)!.settings,
        ceiling: _ceiling,
        child: Stack(
          fit: StackFit.expand,
          children: [
            HeardCloth(widget.session, _jacket),
            const HeardShade(),
            stage,
            HeardCorners(book, close: widget.close, chapters: _chapters),
          ],
        ),
      ),
    );
  }

  Widget _stage(BuildContext context, BoxConstraints box) {
    final d = displayOf(context);
    final cornered = pageMeetsEdges(context);
    final layout = ListeningMetrics(
      viewport: box.biggest,
      screenHeight: MediaQuery.sizeOf(context).height,
      mobile: d.mobile,
      typeScale: MediaQuery.textScalerOf(context).scale(1),
      wrapped: _wrapped,
    );
    final cover = AnimatedScale(
      scale: book.playing ? 1 : .91,
      duration: motion(context, 420),
      curve: Curves.easeOutCubic,
      child: Hero(
        tag: ('listening', book.id),
        child: HeardCover(
          widget.session,
          _jacket,
          Size(
            layout.landscape
                ? math.min(box.maxWidth * .36, 260)
                : math.min(
                    _column,
                    math.min(layout.broadest, 1) * layout.height,
                  ),
            layout.height,
          ),
        ),
      ),
    );
    final controls = ListeningControls(
      book,
      title: book.title,
      credit: book.credit(context.words),
      bookLeft: cornered ? null : book.bookLeft(context.words),
      more: cornered
          ? null
          : (anchor) => unawaited(
              listenTools(anchor, book, book.title, close: widget.close),
            ),
      contents: _chapters,
      short: layout.short && !layout.landscape,
      gapY: layout.gapY,
    );
    final body = layout.landscape
        ? Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              SizedBox(
                width: math.min(box.maxWidth * .36, 260),
                child: Center(child: cover),
              ),
              SizedBox(width: box.maxWidth * .045),
              SizedBox(
                width: math.min(348, box.maxWidth * .49),
                child: controls,
              ),
            ],
          )
        : ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: _column),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (book.error case final error?)
                  SizedBox(
                    height: layout.height,
                    child: Notice(error, retry: book.toggle),
                  )
                else
                  SizedBox(
                    height: layout.height,
                    child: Center(child: cover),
                  ),
                SizedBox(height: layout.gapY),
                controls,
              ],
            ),
          );
    return Stack(
      children: [
        Positioned.fill(
          child: ListeningLayout(
            body: body,
            index: null,
            horizontal: layout.horizontal,
            foot: layout.foot,
            top: layout.top(false),
          ),
        ),
        if (!cornered)
          Align(
            alignment: Alignment.topCenter,
            child: Press(
              context.words.clientCloseBook,
              widget.close,
              SizedBox(
                width: 100,
                height: 44,
                child: Center(
                  child: Container(
                    width: 60,
                    height: 5,
                    decoration: BoxDecoration(
                      color: Tones.of(context).ink.withValues(alpha: .42),
                      borderRadius: BorderRadius.circular(9),
                    ),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}
