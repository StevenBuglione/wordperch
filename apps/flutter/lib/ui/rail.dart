import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../presets.dart';
import 'browse_layout.dart';
import 'wp_glyph.dart';

class Rail extends StatefulWidget {
  const Rail(
    this.d,
    this.title,
    this.count,
    this.item, {
    super.key,
    this.more,
    this.heading,
    this.open,
    this.size,
    this.height,
    this.initial = 0,
    this.shelf = false,
    this.chapters = false,
    this.audio = false,
  });
  final Display d;
  final String title;
  final int count, initial;
  final bool shelf, audio, chapters;
  final String? more;
  final Widget? heading;
  final VoidCallback? open;
  final double? size, height;
  final Widget Function(int index, double width) item;
  @override
  State<Rail> createState() => _RailState();
}

class _RailState extends State<Rail> {
  Display get d => widget.d;
  double get w =>
      widget.size ??
      (d.couch
          ? 182
          : d.wide
          ? 158
          : d.split
          ? 136
          : d.short
          ? 96
          : 108);
  double get spacing => widget.shelf
      ? d.shelfGap * (widget.audio ? 1 : .83)
      : d.split
      ? 20
      : 12;
  double get inset => widget.shelf ? d.shelfInset : 2;
  double get viewport => d.w - 2 * (widget.shelf ? inset : d.gutter);
  late final scroll = ScrollController(
    initialScrollOffset:
        (widget.initial * (w + spacing) - (d.w - d.gutter * 2 - w) / 2).clamp(
          0,
          double.infinity,
        ),
  );
  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  void move(int sign) {
    if (!scroll.hasClients) return;
    final step = w + spacing;
    final page = (viewport / step).floor().clamp(1, widget.count);
    final next = (scroll.offset + sign * step * page).clamp(
      0.0,
      scroll.position.maxScrollExtent,
    );
    if (MediaQuery.disableAnimationsOf(context)) {
      scroll.jumpTo(next);
    } else {
      scroll.animateTo(
        next,
        duration: const Duration(milliseconds: 330),
        curve: curve,
      );
    }
  }

  Widget arrow(bool right) {
    final label = 'Scroll ${widget.title} ${right ? 'right' : 'left'}';
    final remaining = scroll.hasClients && scroll.position.hasContentDimensions
        ? right
              ? scroll.position.extentAfter
              : scroll.position.extentBefore
        : right
        ? 1
        : 0;
    final icon = right ? Icons.chevron_right : Icons.chevron_left;
    final face = Center(
      child: Container(
        width: 36,
        height: 36,
        decoration: pane(),
        child: WpGlyph(icon, size: 19),
      ),
    );
    return SizedBox.square(
      dimension: 44,
      child: remaining > .5
          ? Press(label, () => move(right ? 1 : -1), face)
          : Semantics(
              label: label,
              button: true,
              enabled: false,
              child: Center(child: WpGlyph(icon, size: 19, color: muted)),
            ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final pad = widget.shelf
        ? d.shelfGap * (widget.audio ? .52 : .54)
        : d.couch
        ? 22.0
        : 15.0;
    final arrows =
        (d.name == 'web' || d.narrow) &&
        widget.count * (w + spacing) - spacing > viewport;
    if (widget.count == 0) return const SizedBox.shrink();
    return Padding(
      padding: EdgeInsets.only(
        top: widget.shelf
            ? 0
            : d.couch
            ? 18
            : 8,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Padding(
            padding: widget.shelf
                ? EdgeInsets.symmetric(horizontal: inset, vertical: 5)
                : EdgeInsets.zero,
            child: ConstrainedBox(
              constraints: BoxConstraints(
                minHeight: widget.shelf
                    ? d.couch
                          ? 68
                          : 44
                    : 0,
              ),
              child: Row(
                children: [
                  if (widget.heading != null)
                    Expanded(child: widget.heading!)
                  else if (widget.chapters)
                    Press(
                      widget.title,
                      widget.open!,
                      SizedBox(
                        height: d.couch ? 76 : 46,
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          spacing: d.couch ? 12 : 6,
                          children: [
                            text(
                              widget.title.replaceFirst('  ›', ''),
                              d.couch
                                  ? 41
                                  : d.split
                                  ? 28
                                  : 23,
                              phone: PhoneText.heading,
                              bold: true,
                            ),
                            WpGlyph(
                              Icons.chevron_right,
                              size: d.couch ? 29 : 20,
                              color: muted,
                            ),
                          ],
                        ),
                      ),
                    )
                  else
                    Expanded(
                      child: text(
                        widget.title,
                        d.couch
                            ? 37
                            : d.mobile
                            ? 20
                            : 26,
                        bold: true,
                        lines: 1,
                      ),
                    ),
                  if (widget.chapters && widget.more != null)
                    Expanded(
                      child: Padding(
                        padding: EdgeInsets.only(left: d.couch ? 24 : 18),
                        child: text(
                          widget.more!,
                          d.couch ? 25 : 16,
                          phone: PhoneText.second,
                          lines: 1,
                          color: muted,
                        ),
                      ),
                    )
                  else if (widget.more != null)
                    action(
                      widget.more!,
                      null,
                      widget.open!,
                      flat: true,
                      tint: muted,
                      tv: d.couch,
                    ),
                  if (widget.chapters && widget.more == null) const Spacer(),
                  if (arrows)
                    ListenableBuilder(
                      listenable: scroll,
                      builder: (_, _) =>
                          Row(children: [arrow(false), gap(3), arrow(true)]),
                    ),
                ],
              ),
            ),
          ),
          SizedBox(
            height: (widget.height ?? w / .68) + 2 * pad,
            child: ListView.separated(
              controller: scroll,
              key: PageStorageKey(widget.title),
              scrollDirection: Axis.horizontal,
              padding: EdgeInsets.symmetric(horizontal: inset, vertical: pad),
              itemCount: widget.count,
              separatorBuilder: (_, _) => gap(spacing),
              itemBuilder: (_, index) =>
                  SizedBox(width: w, child: widget.item(index, w)),
            ),
          ),
        ],
      ),
    );
  }
}
