import 'package:material_ui/material_ui.dart';

import '../data/reading_settings.dart';
import '../domain/hyphen_rules.dart';
import 'components.dart';
import 'hyphenation.dart';
import 'page_layout.dart';
import 'page_room.dart';
import 'page_shape.dart';
import 'page_type.dart';
import 'reading_session.dart';
import 'tv/pages.dart';
import 'wide/room.dart';
import 'wide/talk.dart';

class PageFormat {
  PageFormat(BuildContext context, this.r) {
    final d = displayOf(context), look = r.look;
    final turns = pagesTurn(context, look);
    paragraphGap = look.paragraphGap ?? (d.mobile ? .9 : .82);
    continuous = !turns;
    style = pageTextStyle(context, r);
    scaler = MediaQuery.textScalerOf(context);
    columns = d.couch
        ? TvPages.beside(context, r)
        : d.roomy
        ? turns &&
                  look.columns == 2 &&
                  PageSpread.of(context) &&
                  WideRoom.readsInTwo(
                    d.w,
                    look.get('margins'),
                    scaler.scale(style.fontSize!),
                  )
              ? 2
              : 1
        : turns && d.w >= 980 && look.columns == 2
        ? 2
        : 1;
    final tabletSpread =
        columns == 2 && d.sidePanels && look.get('margins') == null;
    const columnWidth = 525.0, outerMargin = 98.0;
    final measure = d.roomy
        ? WideRoom.measure(d.w, columns, look.get('margins'))
        : tabletSpread
        ? columnWidth
        : look.measure(d.mobile);
    gutter = d.couch
        ? TvPages.gutter
        : d.roomy
        ? WideRoom.gutter(d.w)
        : tabletSpread
        ? (d.w - 2 * (measure + outerMargin)).clamp(64.0, 120.0)
        : 64.0;
    inset = d.couch || d.roomy
        ? 0.0
        : d.narrow && look.get('margins') == null
        ? d.inset
        : look.pageMargin(d.mobile).clamp(8.0, d.w * .22);
    spacing = d.couch || pageMeetsEdges(context) ? pageSpacing(r.look) : null;
    title = d.readerChrome
        ? chapterTitleStyle(style, tablet: d.panelLayout)
        : null;
    maxWidth = d.couch
        ? TvPages.width(look, columns)
        : measure * columns + (columns - 1) * gutter + 2 * inset;
  }

  final ReadingSession r;
  late final double paragraphGap, gutter, inset, maxWidth;
  late final bool continuous;
  late final int columns;
  late final TextStyle style;
  late final TextStyle? title;
  late final PageSpacing? spacing;
  late final TextScaler scaler;

  PageLayout resolve(Size size, {List<int>? breaks}) {
    final look = r.look;
    final old = r.pages.current;
    old?.refreshHighlights(r.markup);
    final auto = spacing == null && androidHyphenation && look.hyphens;
    final reset =
        old == null ||
        old.stale ||
        old.autoHyphens != auto ||
        old.style != style ||
        old.titleStyle != title ||
        old.scaler != scaler ||
        old.size != size ||
        old.markup != r.markup ||
        old.dropCaps != look.dropCaps ||
        old.justify != look.justify ||
        old.gap != paragraphGap ||
        old.indent != look.indent ||
        old.shape?.spacing != spacing ||
        old.source != r.text;

    if (!reset && breaks == null) return old;
    return r.pages.current = PageLayout(
      r.text,
      style,
      scaler,
      size,
      markup: r.markup,
      titleStyle: title,
      dropCaps: look.dropCaps,
      justify: look.justify,
      gap: paragraphGap,
      indent: look.indent,
      autoHyphens: auto,
      hyphens: reset ? const [] : breaks ?? const [],
      shape: _shape(size),
    );
  }

  PageShape? _shape(Size size) {
    final chosen = spacing;
    if (chosen == null) return null;
    return PageShape(
      source: r.text,
      style: style,
      scaler: scaler,
      width: size.width - 1,
      spacing: chosen,
      markup: r.markup,
      language: HyphenLanguage.of(r.text),
    );
  }
}

PageSpacing pageSpacing(ReadingSettings look) => (
  gap: look.paragraphGap ?? 0,
  indent: look.get('indent') == null ? 1.42 : look.indent,
  dropCaps: look.get('dropCaps') == 'on',
  hyphens: look.get('hyphens') != 'off',
  justify: look.justify,
);
