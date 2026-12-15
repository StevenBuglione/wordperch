import 'package:flutter/material.dart';
import '../../kit.dart';
import '../../presets.dart';
import 'covers.dart';

/// A shelf owns its own focus reveal, arrows and scroll position.
class Rail extends StatefulWidget {
  const Rail(
    this.d,
    this.title,
    this.count,
    this.item, {
    super.key,
    this.more,
    this.open,
    this.size,
    this.height,
    this.initial = 0,
  });
  final Display d;
  final String title;
  final int count, initial;
  final String? more;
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
  double get spacing => d.split ? 20 : 12;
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
    final next = (scroll.offset + sign * (w + spacing) * 3).clamp(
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

  @override
  Widget build(BuildContext context) {
    final pad = d.couch ? 22.0 : 15.0;
    final arrows =
        d.wide && !d.couch && widget.count * (w + spacing) > d.w - d.gutter * 2;
    if (widget.count == 0) return const SizedBox.shrink();
    return Padding(
      padding: EdgeInsets.only(top: d.couch ? 18 : 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: text(
                  widget.title,
                  d.couch
                      ? 36
                      : d.wide
                      ? 27
                      : 21,
                  bold: true,
                  lines: 1,
                ),
              ),
              if (widget.more != null)
                action(
                  widget.more!,
                  null,
                  widget.open!,
                  flat: true,
                  tint: muted,
                  tv: d.couch,
                ),
              if (arrows) ...[
                circle(
                  'Previous covers',
                  Icons.chevron_left,
                  () => move(-1),
                  size: 36,
                ),
                gap(8),
                circle(
                  'More covers',
                  Icons.chevron_right,
                  () => move(1),
                  size: 36,
                ),
              ],
            ],
          ),
          SizedBox(
            height: (widget.height ?? w / .68) + 2 * pad,
            child: ListView.separated(
              controller: scroll,
              key: PageStorageKey(widget.title),
              scrollDirection: Axis.horizontal,
              padding: EdgeInsets.symmetric(horizontal: 2, vertical: pad),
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
