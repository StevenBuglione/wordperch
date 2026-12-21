import 'package:material_ui/material_ui.dart';
import '../presets.dart';
import '../ui/adaptive.dart';
import '../ui/tones.dart';
import '../ui/typography.dart';
import '../ui/wp_glyph.dart';

extension DiscoveryLayout on Display {
  bool get sideTitle => wide || short && w >= 670;
  double get discoveryEdge => couch
      ? 16
      : short
      ? side.clamp(20, 58)
      : mobile
      ? 20
      : portraitTablet || narrow
      ? inset
      : wideBrowser
      ? (w / 30).clamp(36, 56)
      : (w * (wide ? .031 : .041)).clamp(18, 50);
  double coverHeight(BuildContext context, {bool detail = false}) {
    final scale = MediaQuery.textScalerOf(context).scale(16) / 16;
    final factor = mobile && !short ? scale.clamp(1.0, 1.95) : 1.0;
    return jacketHeight * (detail ? .93 : 1) / factor;
  }

  String progressCaption(BuildContext context, List<String> parts) {
    final scaler = MediaQuery.textScalerOf(context);
    if (!mobile || parts.length < 2 || scaler.scale(16) < 24) {
      return parts.join('  ·  ');
    }
    if (short) return parts.join('\n');
    final caption = parts.join(' · ');
    final line = TextPainter(
      text: TextSpan(
        text: caption,
        style: type(16, optical: true, bold: MediaQuery.boldTextOf(context)),
      ),
      textDirection: Directionality.of(context),
      textScaler: scaler,
    )..layout();
    final fits = line.width <= w - discoveryEdge * 2;
    line.dispose();
    return fits ? caption : parts.join('\n');
  }

  double get jacketHeight => couch
      ? (h * .437).clamp(240, 500)
      : short
      ? (h * .408).clamp(116, 206)
      : wide
      ? (h * (wideBrowser ? .44 : .45)).clamp(208, 430)
      : split || portraitTablet
      ? (h * (portraitTablet ? .342 : .33)).clamp(260, 445)
      : (h * (narrow ? .317 : .308)).clamp(145, w * .74);
  double get displayTitle => couch
      ? 64
      : short
      ? 27
      : wideBrowser
      ? (w * .035).clamp(36, 52)
      : landscapeTablet
      ? (w * .036).clamp(34, 48)
      : wide
      ? (w * .033).clamp(31, 50)
      : split || portraitTablet
      ? 34
      : mobile
      ? 28
      : 26;
  double get shelfHeight =>
      (couch
          ? 250.0
          : short
          ? 123.0
          : mobile
          ? (w * .38).clamp(114, 170)
          : wide
          ? (wideBrowser
                ? (w * .131).clamp(148, 208)
                : (w * .14).clamp(150, 192))
          : (w * .2).clamp(134, 170)) /
      .675;
}

class PhoneCoverTitle extends StatelessWidget {
  const PhoneCoverTitle(this.title, {this.disclosure = false, super.key});
  final bool disclosure;
  final String title;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final style = type(
      d.displayTitle,
      tracking: -.85,
      weight: FontWeight.w700,
      optical: true,
      height: 1.09,
    );
    return LayoutBuilder(
      builder: (context, box) {
        final measure = TextPainter(
          text: TextSpan(text: title, style: style),
          textDirection: Directionality.of(context),
          textScaler: MediaQuery.textScalerOf(context),
          maxLines: 2,
        )..layout(maxWidth: box.maxWidth);
        final long = measure.didExceedMaxLines;
        final fit =
            d.sidePanels &&
                !long &&
                MediaQuery.textScalerOf(context).scale(1) <= 1
            ? (box.maxWidth / (measure.maxIntrinsicWidth + 2)).clamp(.84, 1.0)
            : 1.0;
        final showArrow =
            disclosure && measure.maxIntrinsicWidth + 52 <= box.maxWidth;
        measure.dispose();
        final portrait = d.mobile && !d.short;
        if (long && portrait) {
          return _LongTitle(title, box.maxWidth, preview: disclosure);
        }
        final label = text(
          title,
          long ? (d.panelLayout ? 28 : 22) : d.displayTitle * fit,
          tracking: long ? -.55 : -.85,
          weight: FontWeight.w700,
          lines: long ? 5 : 2,
          height: long ? 1.14 : 1.09,
          align: d.sideTitle ? TextAlign.start : TextAlign.center,
        );
        if (!showArrow) return label;
        return Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            const SizedBox(width: 26),
            Flexible(child: label),
            const SizedBox(width: 6),
            WpGlyph(
              Icons.chevron_right,
              size: 20,
              color: Tones.of(context).coverCaption,
            ),
          ],
        );
      },
    );
  }
}

class _LongTitle extends StatelessWidget {
  const _LongTitle(this.title, this.width, {required this.preview});
  final String title;
  final double width;
  final bool preview;

  @override
  Widget build(BuildContext context) {
    final scaler = MediaQuery.textScalerOf(context);
    final style = type(
      22,
      weight: FontWeight.w700,
      tracking: -.55,
      optical: true,
      height: 1.14,
      color: Tones.of(context).ink,
    );
    final limit = preview ? (scaler.scale(22) >= 33 ? 3 : 5) : null;
    final measure = TextPainter(
      text: TextSpan(text: title, style: style),
      textDirection: Directionality.of(context),
      textScaler: scaler,
      maxLines: limit ?? 6,
    )..layout(maxWidth: width);
    var best = width;
    if (!measure.didExceedMaxLines) {
      final lines = measure.computeLineMetrics();
      if (lines.length > 1 && lines.last.width < width * .55) {
        final height = measure.height;
        var lower = width * .7;
        for (var i = 0; i < 4; i++) {
          final attempt = (lower + best) / 2;
          measure.layout(maxWidth: attempt);
          if (measure.didExceedMaxLines || measure.height > height) {
            lower = attempt;
          } else {
            best = attempt;
          }
        }
      }
    }
    measure.dispose();
    return SizedBox(
      width: best,
      child: Text(
        title,
        style: style,
        maxLines: limit,
        textAlign: TextAlign.center,
        overflow: preview ? TextOverflow.ellipsis : TextOverflow.clip,
      ),
    );
  }
}

class CoverStage extends StatelessWidget {
  const CoverStage({
    super.key,
    required this.art,
    required this.introduction,
    required this.actions,
    this.aside,
    this.progress,
    this.detail = false,
  });
  final Widget art, introduction;
  final Widget? actions, aside, progress;
  final bool detail;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final enlarged =
        d.mobile &&
        !d.short &&
        MediaQuery.textScalerOf(context).scale(16) >= 24;
    final spacing = d.short
        ? 8.0
        : d.couch
        ? 28.0
        : enlarged
        ? 12.0
        : d.mobile
        ? 17.0
        : 19.0;
    final phone = d.mobile && !d.short;
    final split =
        d.short &&
        d.sideTitle &&
        MediaQuery.textScalerOf(context).scale(16) >= 24;
    final trailing = split
        ? Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: spacing,
            children: [?progress, ?actions, ?aside],
          )
        : aside;
    final info = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: d.sideTitle
          ? CrossAxisAlignment.start
          : CrossAxisAlignment.center,
      children: [
        introduction,
        if (!split) ...[
          ?progress,
          if (actions case final controls?) ...[
            SizedBox(height: phone ? (detail || enlarged ? 15 : 21) : spacing),
            controls,
          ],
        ],
      ],
    );
    final edge = d.discoveryEdge;
    final headroom = d.landscapeTablet
        ? ((d.h - 850) * .14).clamp(0.0, 24.0)
        : 0.0;
    final browserGap = d.narrow ? 16.0 : 9.0;
    final coverOffset = detail && d.browserTools
        ? d.browserBarHeight +
              d.jacketHeight -
              d.coverHeight(context, detail: true)
        : 0.0;
    return Padding(
      padding: EdgeInsets.fromLTRB(
        edge,
        d.browserTools
            ? browserGap + coverOffset
            : detail
            ? (d.short
                  ? (d.h * .15).clamp(50, 66)
                  : d.couch
                  ? 108
                  : d.mobile
                  ? (d.h * .098).clamp(66, 86)
                  : d.compactTablet
                  ? 82
                  : d.tabletTools
                  ? 106 + headroom
                  : 66)
            : d.short
            ? (d.h * .048).clamp(8, 20)
            : d.tabletTools
            ? 22 + headroom
            : 16,
        edge,
        d.wideBrowser
            ? 52
            : d.short
            ? detail
                  ? 4
                  : 16
            : d.couch
            ? 54
            : d.compactTablet
            ? 20
            : !detail && d.landscapeTablet
            ? 50
            : detail && d.mobile
            ? 6
            : enlarged
            ? 13
            : 28,
      ),
      child: d.sideTitle
          ? Row(
              crossAxisAlignment: split
                  ? CrossAxisAlignment.center
                  : CrossAxisAlignment.end,
              children: [
                Expanded(
                  child: Padding(
                    padding: EdgeInsetsDirectional.only(
                      end: spacing,
                      bottom: spacing * .5,
                    ),
                    child: info,
                  ),
                ),
                art,
                Expanded(
                  child: Padding(
                    padding: EdgeInsetsDirectional.only(start: spacing),
                    child: trailing,
                  ),
                ),
              ],
            )
          : Column(
              children: [
                art,
                SizedBox(height: spacing),
                info,
                if (aside != null) ...[SizedBox(height: spacing), aside!],
              ],
            ),
    );
  }
}
