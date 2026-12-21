import 'package:material_ui/material_ui.dart';

import 'access_scope.dart';
import 'adaptive.dart';
import 'glass_surface.dart';
import 'motion.dart';
import 'navigation_mark.dart';
import 'phone_tab_fold.dart';
import 'phone_tab_track.dart';
import 'press.dart';
import 'tones.dart';
import 'typography.dart';

typedef GlassTabItem = ({
  String title,
  IconData icon,
  VoidCallback open,
  FocusNode? focus,
});

class GlassTabs extends StatefulWidget {
  const GlassTabs({
    super.key,
    required this.tabs,
    required this.index,
    required this.phone,
    required this.tv,
    required this.labels,
    this.leading,
    this.horizontal = false,
    this.autofocus = true,
  });
  final List<GlassTabItem> tabs;
  final int index;
  final bool phone, tv, labels, horizontal, autofocus;

  final Widget? leading;
  @override
  State<GlassTabs> createState() => _Tabs();
}

class _Tabs extends State<GlassTabs> {
  double? drag;
  int? focused;
  final _remote = <String, FocusNode>{};

  FocusNode _node(GlassTabItem item) =>
      item.focus ??
      _remote.putIfAbsent(item.title, () => FocusNode(debugLabel: item.title));

  @override
  void didUpdateWidget(GlassTabs oldWidget) {
    super.didUpdateWidget(oldWidget);
    final index = widget.index;
    if (!widget.tv ||
        index < 0 ||
        index == oldWidget.index ||
        focused == null) {
      return;
    }
    _node(widget.tabs[index]).requestFocus();
  }

  @override
  void dispose() {
    for (final node in _remote.values) {
      node.dispose();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final phone = widget.phone,
        tv = widget.tv,
        labels = widget.labels,
        tabs = widget.tabs,
        index = widget.index;
    final tone = Tones.of(context);
    final screen = displayOf(context);
    final tablet = screen.tabletTools;
    final desktop = screen.browserTools;
    final tapSize = tablet ? 48.0 : 44.0;
    final margin = widget.leading == null ? 0.0 : tapSize;
    final size = MediaQuery.textScalerOf(context).scale(1);
    final height = tv
        ? 68.0
        : phone && labels && !widget.horizontal
        ? 54.0
        : tapSize;
    final width = tv
        ? 144.0
        : labels && !phone && tablet
        ? 96.0
        : labels && !phone
        ? (screen.narrow
              ? 80.0
              : desktop
              ? 77.0
              : 86.0)
        : 52.0;
    return LayoutBuilder(
      builder: (context, box) {
        final compact =
            !tv &&
            !phone &&
            (size > 1.3 || box.maxWidth < tabs.length * 78 + margin);
        final barWidth = phone
            ? box.maxWidth
            : (width * tabs.length + 8 + margin).clamp(0.0, box.maxWidth);
        final portrait = phone && !widget.horizontal;
        final gutter = portrait
            ? ((barWidth - 8 - margin - 44 * tabs.length) / 2).clamp(0.0, 5.0)
            : 0.0;
        final unit = (barWidth - 8 - margin - 2 * gutter) / tabs.length;
        final inline = widget.horizontal && labels && unit >= 94 && size <= 1.3;
        final highlight = tv && focused != null && focused! < tabs.length;
        final location = highlight
            ? focused!.toDouble()
            : drag?.clamp(0.0, tabs.length - 1.0) ?? index.toDouble();
        final onIndex = location.round();
        final dragging = drag != null;
        final holding =
            dragging && portrait && !MediaQuery.disableAnimationsOf(context);
        final offset = (location - onIndex) * unit;
        final extra =
            gutter * 1.6 +
            (holding ? 5 + (offset.abs() * .48).clamp(0.0, 17.0) : 0.0);
        final center = portrait && !holding ? onIndex.toDouble() : location;
        final target = margin + gutter + center * unit - extra / 2;
        final left = holding
            ? target.clamp(
                0.0,
                (barWidth - 8 - unit - extra).clamp(0.0, barWidth),
              )
            : target;
        final track =
            portrait &&
            tone == Tones.phoneDark &&
            index >= 0 &&
            widget.leading == null &&
            !MediaQuery.disableAnimationsOf(context) &&
            !MediaQuery.highContrastOf(context) &&
            !AccessScope.opaque(context);
        void update(double x) {
          final logical = Directionality.of(context) == TextDirection.rtl
              ? barWidth - x
              : x;
          setState(
            () => drag = ((logical - 4 - margin - gutter) / unit - .5).clamp(
              0.0,
              tabs.length - 1.0,
            ),
          );
        }

        Widget label(int n, bool on, Color color) => FittedBox(
          fit: BoxFit.scaleDown,
          child: text(
            tabs[n].title,
            inline
                ? 14
                : portrait
                ? 10.5
                : phone
                ? 11.0
                : tv
                ? 27
                : tablet
                ? 19
                : desktop
                ? 17
                : 16,
            weight: portrait && on
                ? FontWeight.w600
                : phone || tablet || desktop || tv
                ? FontWeight.w500
                : FontWeight.w600,
            height: portrait ? 1.1 : 1.26,
            tracking: phone ? 0 : -.3,
            color: color,
            lines: 1,
          ),
        );

        Widget item(int n, PhoneTabLens? lens) {
          final tab = tabs[n];
          Widget face(bool on) {
            final icon =
                phone || compact || !labels || tab.icon == Icons.search;
            final color = highlight && on
                ? const Color(0xff07111e)
                : (highlight ? n == index : on)
                ? GlassSurface.selection(context)
                : tone.ink;
            final title = label(n, on, color);
            return inline
                ? Padding(
                    padding: const EdgeInsets.symmetric(horizontal: 5),
                    child: Row(
                      mainAxisAlignment: MainAxisAlignment.center,
                      spacing: 5,
                      children: [
                        NavigationMark(tab.icon, color, 19),
                        Flexible(child: title),
                      ],
                    ),
                  )
                : Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    spacing: portrait ? 1 : 2,
                    children: [
                      if (portrait)
                        AnimatedScale(
                          scale: lens == null && holding && on ? 1.12 : 1,
                          duration: motion(context, 180),
                          curve: curve,
                          child: NavigationMark(
                            tab.icon,
                            color,
                            size <= 1.5 ? 28 : 24,
                          ),
                        )
                      else if (icon)
                        NavigationMark(tab.icon, color, tv ? 30 : 24),
                      if (!icon || phone && labels && !widget.horizontal)
                        Flexible(
                          child: Padding(
                            padding: EdgeInsets.symmetric(
                              horizontal: screen.narrow ? 6 : 2,
                            ),
                            child: MediaQuery.withClampedTextScaling(
                              maxScaleFactor: (unit / 52).clamp(1.0, 1.35),
                              child: title,
                            ),
                          ),
                        ),
                    ],
                  );
          }

          return Semantics(
            selected: n == index,
            child: Press(
              tab.title,
              tab.open,
              SizedBox(
                width: unit,
                height: height,
                child: lens?.face(context, n, face) ?? face(n == onIndex),
              ),
              first: tv && widget.autofocus && n == index,
              focusNode: tv ? _node(tab) : tab.focus,
              solidFocus: tv,
              focusChanged: tv
                  ? (active) {
                      if (!mounted || !active && focused != n) return;
                      setState(() => focused = active ? n : null);
                    }
                  : null,
              pointerFeedback: !track || (lens == null && n != index),
              grow: false,
            ),
          );
        }

        final fold = portrait ? PhoneTabFold.of(context) : null;
        if (fold != null && fold.progress > 0 && tabs.length >= 2) {
          return FoldingTabs(
            fold: fold,
            count: tabs.length,
            selected: index,
            width: barWidth,
            height: height + 8,
            gutter: gutter,
            unit: unit,
            iconSize: size <= 1.5 ? 28 : 24,
            middle: (i) => item(i, null),
            label: labels ? label : null,
          );
        }

        Widget row(PhoneTabLens? lens) => Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (gutter > 0) SizedBox(width: gutter),
            if (widget.leading != null)
              SizedBox.square(dimension: margin, child: widget.leading),
            for (int i = 0; i < tabs.length; i++) item(i, lens),
            if (gutter > 0) SizedBox(width: gutter),
          ],
        );
        return SizedBox(
          width: barWidth,
          child: GestureDetector(
            excludeFromSemantics: true,
            onHorizontalDragStart: phone
                ? (e) => update(e.localPosition.dx)
                : null,
            onHorizontalDragUpdate: phone
                ? (e) => update(e.localPosition.dx)
                : null,
            onHorizontalDragCancel: phone
                ? () => setState(() => drag = null)
                : null,
            onHorizontalDragEnd: phone
                ? (_) {
                    final n = drag?.round();
                    setState(() => drag = null);
                    if (n != null && n >= 0 && n < tabs.length && n != index) {
                      tabs[n].open();
                    }
                  }
                : null,
            child: Listener(
              onPointerCancel: (_) => setState(() => drag = null),
              child: track
                  ? PhoneTabTrack(
                      index: index,
                      drag: drag,
                      gutter: gutter,
                      unit: unit,
                      height: height,
                      row: row,
                    )
                  : GlassSurface(
                      overArtwork: portrait,
                      child: Padding(
                        padding: const EdgeInsets.all(4),
                        child: Stack(
                          children: [
                            if (index >= 0 || highlight)
                              AnimatedPositionedDirectional(
                                duration: drag != null
                                    ? Duration.zero
                                    : motion(context, tv ? 190 : 285),
                                curve: Curves.easeOutCubic,
                                start: left,
                                top: 0,
                                height: height,
                                width: unit + extra,
                                child: DecoratedBox(
                                  key: const ValueKey('tab-lens'),
                                  decoration: BoxDecoration(
                                    borderRadius: BorderRadius.circular(80),
                                    color: highlight || tone == Tones.paper
                                        ? Colors.white
                                        : const Color(0x8004070d),
                                    border: Border.all(
                                      color: tone.ink.withValues(alpha: .12),
                                      width: .7,
                                    ),
                                  ),
                                ),
                              ),
                            row(null),
                          ],
                        ),
                      ),
                    ),
            ),
          ),
        );
      },
    );
  }
}
