import 'package:material_ui/material_ui.dart';
import '../presets.dart';
import '../ui/adaptive.dart';
import '../ui/tones.dart';
import '../ui/typography.dart';

extension DiscoveryLayout on Display {
  bool get sideTitle => wide || short && w >= 670;
  double get discoveryEdge => couch
      ? 16
      : short
      ? side.clamp(20, 58)
      : 20;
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
        style: type(17, optical: true, bold: MediaQuery.boldTextOf(context)),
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
      : (h * .308).clamp(145, w * .74);
  double get displayTitle => couch
      ? 64
      : short
      ? 27
      : 28;
  double get shelfHeight =>
      (couch
          ? 250.0
          : short
          ? 123.0
          : (w * .38).clamp(114, 170)) /
      .675;
}

class PhoneCoverTitle extends StatelessWidget {
  const PhoneCoverTitle(this.title, {super.key});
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
        measure.dispose();
        final portrait = !d.short;
        if (long && portrait) {
          return _LongTitle(title, box.maxWidth);
        }
        return text(
          title,
          long ? 20 : d.displayTitle,
          tracking: long ? -.55 : -.85,
          weight: FontWeight.w700,
          lines: long ? 5 : 2,
          height: long ? 1.14 : 1.09,
          align: d.sideTitle ? TextAlign.start : TextAlign.center,
        );
      },
    );
  }
}

class _LongTitle extends StatelessWidget {
  const _LongTitle(this.title, this.width);
  final String title;
  final double width;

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
    final measure = TextPainter(
      text: TextSpan(text: title, style: style),
      textDirection: Directionality.of(context),
      textScaler: scaler,
      maxLines: 6,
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
        textAlign: TextAlign.center,
        overflow: TextOverflow.clip,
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
        !d.short && MediaQuery.textScalerOf(context).scale(16) >= 24;
    final spacing = d.short
        ? 8.0
        : enlarged
        ? 12.0
        : 17.0;
    final phone = !d.short;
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
    return Padding(
      padding: EdgeInsets.fromLTRB(
        edge,
        detail
            ? (d.short ? (d.h * .15).clamp(50, 66) : 60)
            : d.short
            ? (d.h * .048).clamp(8, 20)
            : 16,
        edge,
        d.short
            ? detail
                  ? 4
                  : 16
            : detail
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
