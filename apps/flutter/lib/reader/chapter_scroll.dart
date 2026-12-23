import 'package:flutter/rendering.dart' show ScrollDirection;
import 'package:material_ui/material_ui.dart';

import '../domain/text_anchor.dart';
import 'page_layout.dart';
import 'page_room.dart';
import 'passage_lift.dart';

class ChapterScroll extends StatefulWidget {
  const ChapterScroll(
    this.layout,
    this.location,
    this.surface,
    this.end,
    this.changed, {
    this.room,
    this.remote,
    this.passage,
    this.selection,
    this.showContext = false,
    this.endReached,
    super.key,
  });
  final PageLayout layout;
  final PageRoom? room;
  final PassageWindow? passage;
  final ReadRange? selection;
  final bool showContext;
  final ValueChanged<ValueChanged<bool>>? remote;
  final VoidCallback? endReached;
  final int location;
  final Widget Function(int start, int end) surface;
  final Widget end;
  final void Function(ReadRange visible, bool moved) changed;
  @override
  State<ChapterScroll> createState() => _ChapterScroll();
}

class _ChapterScroll extends State<ChapterScroll> {
  final center = GlobalKey();
  late final geometry = widget.layout.geometry;
  late final origin = geometry.indexAt(widget.location);
  late final base = geometry.part(origin)!.top;
  late final scroll = ScrollController(
    initialScrollOffset:
        (widget.showContext
            ? geometry.passagePosition(widget.location)
            : geometry.position(widget.location)) -
        base,
    keepScrollOffset: false,
  );
  int? reported;
  bool queued = false, moved = false;
  int turnId = 0;
  Future<void> turn(bool next) async {
    if (!mounted ||
        !scroll.hasClients ||
        !scroll.position.hasContentDimensions) {
      return;
    }
    final position = scroll.position;
    if (next && position.extentAfter < .5) {
      widget.endReached?.call();
      return;
    }
    if (!next && position.extentBefore < .5) return;
    final to =
        (position.pixels + position.viewportDimension * (next ? .85 : -.85))
            .clamp(position.minScrollExtent, position.maxScrollExtent);
    final step = ++turnId;
    if (MediaQuery.disableAnimationsOf(context)) {
      scroll.jumpTo(to);
    } else {
      await scroll.animateTo(
        to,
        duration: const Duration(milliseconds: 280),
        curve: Curves.easeOutCubic,
      );
    }
    if (!mounted || step != turnId) return;
    queue(true);
    WidgetsBinding.instance.scheduleFrame();
  }

  @override
  void initState() {
    super.initState();
    widget.remote?.call(turn);
    scroll.addListener(follow);
    widget.passage?.level.addListener(follow);
    queue(false);
  }

  void follow() {
    if (!scroll.hasClients) return;
    final raised = lift * (widget.passage?.level.value.clamp(0.0, 1.0) ?? 0);
    widget.room?.scrolled.value = base + scroll.offset + raised;
  }

  @override
  void didUpdateWidget(ChapterScroll old) {
    super.didUpdateWidget(old);
    widget.remote?.call(turn);
    if (widget.passage?.level != old.passage?.level) {
      old.passage?.level.removeListener(follow);
      widget.passage?.level.addListener(follow);
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) follow();
      });
    }
    if (widget.location != old.location && widget.location != reported) {
      turnId++;
      final target = geometry.position(widget.location) - base;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted || !scroll.hasClients) return;
        reported = null;
        scroll.jumpTo(target);
        queue(false);
      });
    }
  }

  void queue(bool user) {
    moved |= user;
    if (queued) return;
    queued = true;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      queued = false;
      if (!mounted ||
          !scroll.hasClients ||
          !scroll.position.hasContentDimensions) {
        return;
      }
      follow();
      final range = geometry.visible(
        base + scroll.offset,
        widget.room == null
            ? scroll.position.viewportDimension
            : widget.layout.size.height,
      );
      final changed = moved;
      moved = false;
      if (changed) reported = range.start;
      widget.changed(range, changed);
    });
  }

  @override
  void dispose() {
    widget.passage?.level.removeListener(follow);
    scroll.dispose();
    super.dispose();
  }

  Widget? tile(int i) {
    final part = geometry.part(i);
    if (part == null) return null;
    return SizedBox(
      height: part.height,
      child: widget.surface(part.start, part.end),
    );
  }

  double get lift {
    final window = widget.passage;
    final range = widget.selection;
    if (window == null || range == null || range.start >= range.end) {
      return 0;
    }
    final origin =
        base +
        (scroll.hasClients && scroll.position.hasPixels
            ? scroll.offset
            : scroll.initialScrollOffset);
    final first = geometry.lineAt(range.start);
    if (first == null) return 0;
    final top = first.top - origin;
    if (top < 0 || top > widget.layout.size.height) return 0;
    final last = geometry.lineAt(range.end - 1) ?? first;
    return window.lift(top, last.bottom - origin);
  }

  @override
  Widget build(BuildContext context) => PassageLift(
    widget.passage,
    lift,
    NotificationListener<ScrollNotification>(
      onNotification: (n) {
        if (n.depth == 0 &&
            n is ScrollUpdateNotification &&
            scroll.hasClients) {
          queue(
            scroll.position.userScrollDirection != ScrollDirection.idle ||
                n.dragDetails != null,
          );
        }
        return false;
      },
      child: LayoutBuilder(
        builder: (context, box) {
          final top = widget.room?.top ?? 0, clear = widget.room?.clear ?? 0;
          return CustomScrollView(
            primary: false,
            physics: widget.remote != null
                ? const NeverScrollableScrollPhysics()
                : null,
            controller: scroll,
            center: center,
            anchor: top / box.maxHeight,
            slivers: [
              if (top > 0) SliverToBoxAdapter(child: SizedBox(height: top)),
              if (origin > 0)
                SliverList.builder(
                  itemCount: origin,
                  itemBuilder: (_, i) => tile(origin - i - 1),
                ),
              SliverList.builder(
                key: center,
                itemBuilder: (_, i) => tile(origin + i),
              ),
              SliverToBoxAdapter(child: widget.end),
              if (clear > 0) SliverToBoxAdapter(child: SizedBox(height: clear)),
            ],
          );
        },
      ),
    ),
  );
}
