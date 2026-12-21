import 'package:material_ui/material_ui.dart';

import 'components.dart';
import 'hyphenation.dart';
import 'page_layout.dart';
import 'page_type.dart';
import 'reading_session.dart';

class PageFormat {
  PageFormat(BuildContext context, this.r) {
    final d = displayOf(context), look = r.look;
    paragraphGap =
        look.paragraphGap ??
        (d.couch
            ? .8
            : d.mobile
            ? .9
            : .82);
    continuous = d.couch || !look.paged;
    columns = !d.couch && look.paged && d.w >= 980 && look.columns == 2 ? 2 : 1;
    final tabletSpread =
        columns == 2 && d.sidePanels && look.get('margins') == null;
    const columnWidth = 525.0, outerMargin = 98.0;
    final measure = tabletSpread ? columnWidth : look.measure(d.mobile);
    gutter = tabletSpread
        ? (d.w - 2 * (measure + outerMargin)).clamp(64.0, 120.0)
        : 64.0;
    inset = d.couch
        ? 0.0
        : d.narrow && look.get('margins') == null
        ? d.inset
        : look.pageMargin(d.mobile).clamp(8.0, d.w * .22);
    style = pageTextStyle(context, r);
    title = d.readerChrome
        ? chapterTitleStyle(style, tablet: d.panelLayout)
        : null;
    scaler = MediaQuery.textScalerOf(context);
    maxWidth = d.couch
        ? look.tvMeasure
        : measure * columns + (columns - 1) * gutter + 2 * inset;
  }

  final ReadingSession r;
  late final double paragraphGap, gutter, inset, maxWidth;
  late final bool continuous;
  late final int columns;
  late final TextStyle style;
  late final TextStyle? title;
  late final TextScaler scaler;

  PageLayout resolve(Size size, {List<int>? breaks}) {
    final look = r.look;
    final old = r.pages.current;
    old?.refreshHighlights(r.markup);
    final auto = androidHyphenation && look.hyphens;
    final reset =
        old == null ||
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
    );
  }
}
