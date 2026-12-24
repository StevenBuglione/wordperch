import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../chapter_name.dart';
import '../i18n/language.dart';
import '../listening_layout.dart';
import '../reading_session.dart';
import 'gives_way.dart';
import 'room.dart';

class TitlePlace {
  const TitlePlace(this.box, this.lines, this.scaler);
  final Rect box;
  final int lines;
  final TextScaler scaler;

  static const _gap = 14.0;
  static const _scales = [double.infinity, 2.0, 1.6, 1.3, 1.0];

  factory TitlePlace.of(
    BuildContext context,
    String title,
    String? chapter, {
    double wordFoot = 0,
  }) {
    final room = CornerRoom.of(context);
    final full = MediaQuery.textScalerOf(context);
    final usual = ListeningMetrics(
      viewport: Size(
        room.screen.width,
        room.screen.height - room.safe.vertical,
      ),
      screenHeight: room.screen.height,
      mobile: true,
      typeScale: full.scale(1),
    );
    final left = usual.horizontal;
    final width = room.screen.width - 2 * left;
    final direction = Directionality.of(context);
    double tall(String words, TextStyle style, TextScaler scaler, int lines) {
      final painter = TextPainter(
        text: TextSpan(text: words, style: style),
        textDirection: direction,
        textScaler: scaler,
        maxLines: lines,
      )..layout(maxWidth: width);
      final height = painter.height;
      painter.dispose();
      return height;
    }

    final heading = titleStyle(context), under = chapterStyle(context);
    final first =
        room.safe.top +
        usual.headingTop(
          title: tall('A', heading, full, 1),
          chapter: tall('A', under, full, 1),
          clock: tall('0', clockStyle(context), full, 1),
        );
    final foot = room.view.top - _gap;
    for (final most in _scales) {
      final scaler = most.isFinite ? full.clamp(maxScaleFactor: most) : full;
      final one = tall('A', heading, scaler, 1);
      final line = chapter == null ? 0.0 : tall('A', under, scaler, 1);
      for (final lines in [2, 1]) {
        final height = tall(title, heading, scaler, lines);
        final top = math.max(first + one - height, wordFoot + _gap);
        final last = most == _scales.last && lines == 1;
        if (top + height + line > foot && !last) continue;
        final at = math.min(top, foot - height - line);
        return TitlePlace(
          Rect.fromLTWH(left, at, width, height + line),
          lines,
          scaler,
        );
      }
    }
    throw StateError('No place for the title');
  }

  static TextStyle titleStyle(BuildContext context) => _style(
    context,
    20,
    weight: FontWeight.w600,
    tracking: -.45,
    color: Tones.of(context).ink,
  );

  static TextStyle chapterStyle(BuildContext context) => _style(
    context,
    17,
    tracking: -.35,
    color: Tones.of(context).ink.withValues(alpha: .77),
  );

  static TextStyle clockStyle(BuildContext context) =>
      type(13, weight: FontWeight.w600);

  static TextStyle _style(
    BuildContext context,
    double size, {
    required double tracking,
    required Color color,
    FontWeight? weight,
  }) {
    final bold = MediaQuery.boldTextOf(context);
    return type(
      size,
      optical: true,
      bold: bold,
      tracking: tracking,
      color: color,
      weight: bold && (weight?.value ?? 400) < 600 ? FontWeight.w600 : weight,
    );
  }
}

class BookAndChapter extends StatefulWidget {
  const BookAndChapter(
    this.r,
    this.title, {
    required this.shown,
    required this.contents,
    super.key,
  });
  final ReadingSession r;
  final String title;
  final bool shown;
  final VoidCallback contents;

  @override
  State<BookAndChapter> createState() => _BookAndChapterState();
}

class _BookAndChapterState extends State<BookAndChapter> {
  Object? _for;
  late TitlePlace _place;

  @override
  void didUpdateWidget(BookAndChapter oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!widget.shown || oldWidget.shown) return;
    if (!MediaQuery.accessibleNavigationOf(context)) return;
    unawaited(
      SemanticsService.sendAnnouncement(
        View.of(context),
        [widget.title, ?chapterLine(context.words, widget.r)].join(', '),
        Directionality.of(context),
      ),
    );
  }

  TitlePlace _placed(String? chapter, double wordFoot) {
    final now = (
      widget.title,
      chapter,
      wordFoot,
      MediaQuery.sizeOf(context),
      MediaQuery.viewPaddingOf(context),
      MediaQuery.textScalerOf(context),
      MediaQuery.boldTextOf(context),
    );
    if (now == _for) return _place;
    _for = now;
    final safe = MediaQuery.viewPaddingOf(context).top;
    _place = TitlePlace.of(
      context,
      widget.title,
      chapter,
      wordFoot: safe + wordFoot,
    );
    final top = _place.box.top - safe;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) widget.r.titleRoom.top.value = top;
    });
    return _place;
  }

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: widget.r.titleRoom.wordFoot,
    builder: (context, wordFoot, _) {
      final chapter = chapterLine(context.words, widget.r);
      final place = _placed(chapter, wordFoot);
      return Stack(
        children: [
          Positioned.fromRect(
            rect: place.box,
            child: GivesWay(
              widget.r,
              child: BesideGlass(_words(context, place, chapter)),
            ),
          ),
        ],
      );
    },
  );

  Widget _words(BuildContext context, TitlePlace place, String? chapter) =>
      Align(
        alignment: AlignmentDirectional.topStart,
        child: Press(
          [widget.title, ?chapter, context.words.readerContents].join(', '),
          widget.contents,
          Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                widget.title,
                style: TitlePlace.titleStyle(context),
                textScaler: place.scaler,
                maxLines: place.lines,
                overflow: TextOverflow.ellipsis,
              ),
              if (chapter != null)
                Text(
                  chapter,
                  style: TitlePlace.chapterStyle(context),
                  textScaler: place.scaler,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                ),
            ],
          ),
          grow: false,
          feel: true,
        ),
      );
}
