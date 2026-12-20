import 'package:flutter/material.dart';
import '../presets.dart';
import '../ui/adaptive.dart';

extension DiscoveryLayout on Display {
  bool get sideTitle => wide || short && w >= 670;
  double get discoveryEdge => couch
      ? 16
      : short
      ? side.clamp(20, 58)
      : mobile
      ? 20
      : (w * (wide ? .031 : .041)).clamp(18, 50);
  double get detailJacketHeight => jacketHeight * .93;
  double get jacketHeight => couch
      ? (h * .437).clamp(240, 500)
      : short
      ? (h * .408).clamp(116, 206)
      : wide
      ? (h * .45).clamp(208, 430)
      : split
      ? (h * .33).clamp(260, 445)
      : (h * .308).clamp(145, w * .74);
  double get displayTitle => couch
      ? 64
      : short
      ? 27
      : wide
      ? (w * .033).clamp(31, 50)
      : split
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
          ? (w * .14).clamp(150, 192)
          : (w * .2).clamp(134, 170)) /
      .675;
}

class CoverStage extends StatelessWidget {
  const CoverStage({
    super.key,
    required this.art,
    required this.introduction,
    required this.actions,
    this.aside,
    this.detail = false,
  });
  final Widget art, introduction;
  final Widget? actions, aside;
  final bool detail;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final spacing = d.short
        ? 8.0
        : d.couch
        ? 28.0
        : d.mobile
        ? 17.0
        : 19.0;
    final phone = d.mobile && !d.short;
    final info = Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: d.sideTitle
          ? CrossAxisAlignment.start
          : CrossAxisAlignment.center,
      children: [
        introduction,
        if (actions case final controls?) ...[
          SizedBox(height: phone ? (detail ? 15 : 21) : spacing),
          controls,
        ],
      ],
    );
    final edge = d.discoveryEdge;
    return Padding(
      padding: EdgeInsets.fromLTRB(
        edge,
        detail
            ? (d.short
                  ? 58
                  : d.couch
                  ? 108
                  : d.mobile
                  ? (d.h * .098).clamp(66, 86)
                  : d.narrow && d.h >= 700
                  ? 106
                  : 66)
            : d.short
            ? 8
            : 16,
        edge,
        d.short
            ? detail
                  ? 4
                  : 16
            : d.couch
            ? 54
            : detail && d.mobile
            ? 13
            : 28,
      ),
      child: d.sideTitle
          ? Row(
              crossAxisAlignment: CrossAxisAlignment.end,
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
                    child: aside,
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
