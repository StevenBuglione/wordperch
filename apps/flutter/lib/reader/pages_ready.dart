import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import 'components.dart';
import 'page_format.dart';
import 'page_layout.dart';
import 'page_room.dart';
import 'reading_session.dart';
import 'tv/pages.dart';

abstract final class PagesReady {
  static const _atOnce = Duration(milliseconds: 60);
  static const _whileUnseen = Duration(milliseconds: 22);
  static const _seen = .4;

  static Size? area(BuildContext context, PageFormat format) {
    final couch = displayOf(context).couch;
    if (!couch && !pageMeetsEdges(context)) return null;
    final screen = MediaQuery.of(context);
    final (above, below) = couch
        ? (TvPages.top, TvPages.foot)
        : roomBehindBars(context);
    final height = screen.size.height - above - below;
    final wide =
        math.min(
          screen.size.width - screen.padding.horizontal,
          format.maxWidth,
        ) -
        2 * format.inset;
    if (height < 50 || wide < 30) return null;
    final columns = format.columns;
    return Size((wide - (columns - 1) * format.gutter) / columns, height);
  }

  static bool within(
    Duration most,
    PageLayout page,
    int offset,
    PageFormat format,
  ) {
    final spent = Stopwatch()..start();
    do {
      if (page.prepareStep(
        offset,
        continuous: format.continuous,
        columns: format.columns,
      )) {
        return true;
      }
    } while (spent.elapsed < most);
    return false;
  }

  static bool begin(BuildContext context, ReadingSession r) =>
      switch (_asked(context, r)) {
        (final page, final format) => within(_atOnce, page, r.offset, format),
        null => true,
      };

  static Future<void> open(BuildContext context, ReadingSession r) async {
    final asked = _asked(context, r);
    if (asked == null) return;
    final (page, format) = asked;
    final route = ModalRoute.of(context);
    final scheduler = SchedulerBinding.instance;
    var most = _atOnce;
    while (context.mounted && r.pages.current == page) {
      if (within(most, page, r.offset, format)) return;
      final arrives = route?.animation;
      final moves = arrives?.isAnimating ?? false;
      most = moves && arrives!.value < _seen ? _whileUnseen : _atOnce;
      await (moves
          ? scheduler.endOfFrame
          : Future<void>.delayed(Duration.zero));
    }
  }

  static (PageLayout, PageFormat)? _asked(
    BuildContext context,
    ReadingSession r,
  ) {
    if (r.focus || r.listening || r.original || r.text.isEmpty) return null;
    final format = PageFormat(context, r), size = area(context, format);
    return size == null ? null : (format.resolve(size), format);
  }
}
