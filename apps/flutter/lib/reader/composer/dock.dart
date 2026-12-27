import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/navigation_mark.dart';
import '../dock_scroll.dart';
import '../landscape_dock.dart';
import '../live/talk.dart';
import '../phone_bar.dart';
import '../portrait_dock.dart';
import '../watch/film_capsule.dart';
import '../wide/column.dart';
import 'book_tint.dart';
import 'composer.dart';
import 'desk.dart';
import 'panels.dart';

class ChatDock extends StatefulWidget {
  const ChatDock(
    this.desk, {
    required this.active,
    required this.safeBottom,
    required this.talk,
    this.dock,
    this.live,
    this.bar = false,
    this.headed = false,
    super.key,
  });
  final ChatDesk desk;
  final bool active;
  final double safeBottom;
  final Widget? Function(ValueNotifier<double> fold)? dock;
  final VoidCallback? talk;
  final LiveTalk? live;
  final bool bar, headed;

  static const header = 64.0;
  static const over = PortraitDock.height + PortraitDock.gap;
  bool get alone => dock == null;

  @override
  State<ChatDock> createState() => _ChatDockState();
}

class _ChatDockState extends State<ChatDock> with TickerProviderStateMixin {
  late final sway = AnimationController(
    vsync: this,
    value: widget.active ? 1 : 0,
  );
  late final wide = AnimationController(
    vsync: this,
    value: widget.desk.focus.hasFocus ? 1 : 0,
  );
  late final seated = AnimationController(vsync: this, value: 1);
  bool pulling = false, tight = false, shown = true;
  ValueNotifier<ComposerPanel> get panel => desk.panel;
  double goal = 1;
  bool focused = false;
  ChatDesk get desk => widget.desk;

  @override
  void initState() {
    super.initState();
    goal = _goal;
    desk
      ..writing.addListener(_settle)
      ..focus.addListener(_settle)
      ..pull.addListener(_pulled);
  }

  @override
  void didUpdateWidget(ChatDock old) {
    super.didUpdateWidget(old);
    if (old.active && !widget.active) panel.value = ComposerPanel.none;
    _settle();
    _seat();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    tight = FilmCapsule.due(context);
    _seat();
  }

  @override
  void dispose() {
    desk
      ..writing.removeListener(_settle)
      ..focus.removeListener(_settle)
      ..pull.removeListener(_pulled);
    seated.dispose();
    sway.dispose();
    wide.dispose();
    super.dispose();
  }

  double get _goal =>
      widget.active && (desk.writing.value || widget.alone) ? 1 : 0;

  double get _focus =>
      widget.alone ? 1 : Curves.easeOut.transform(wide.value.clamp(0, 1));

  void _pulled() {
    final at = desk.pull.value;
    if (at == null) {
      goal = double.nan;
      return _settle();
    }
    if (!widget.active || desk.focus.hasFocus) return;
    if (!pulling) {
      pulling = true;
      panel.value = ComposerPanel.none;
      sway.stop();
    }
    sway.value = at;
  }

  void _seat() {
    final next = !tight || goal == 0;
    if (next != shown) {
      shown = next;
      final still = MediaQuery.disableAnimationsOf(context);
      seated.spring(shown ? 1 : 0, UiSpring.turn, still: still);
    }
    final above = widget.bar && shown && goal != 0 ? ChatDock.over : 0.0;
    if (desk.above.value == above) return;
    scheduleMicrotask(() {
      if (mounted) desk.above.value = above;
    });
  }

  DockPlayer _held(double width, {required bool typing}) {
    final place = _place(width);
    return (
      lifted: typing ? 1 : sway.value,
      over: typing ? 0 : place.bottom + place.height + PortraitDock.gap,
      shown: seated.value.clamp(0, 1),
    );
  }

  void _settle() {
    if (!mounted) return;
    final still = MediaQuery.disableAnimationsOf(context);
    final next = _goal;
    if (next != goal) {
      if (next == 0 && sway.value > .5) _unfold();
      pulling = false;
      goal = next;
      if (next == 0) panel.value = ComposerPanel.none;
      sway.spring(next, UiSpring.turn, still: still);
      _seat();
      setState(() {});
    }
    final on = desk.focus.hasFocus;
    if (on != focused) {
      focused = on;
      wide.spring(on ? 1 : 0, UiSpring.turn, still: still);
      setState(() {});
    }
  }

  void _unfold() {
    void open() {
      if (!mounted) return;
      desk.fold.value = 0;
      DockScroll.maybeOf(context)?.reset();
    }

    if (SchedulerBinding.instance.schedulerPhase ==
        SchedulerPhase.persistentCallbacks) {
      WidgetsBinding.instance.addPostFrameCallback((_) => open());
    } else {
      open();
    }
  }

  void showTabs() {
    desk.focus.unfocus();
    desk.writing.value = false;
  }

  @override
  Widget build(BuildContext context) =>
      TextFieldTapRegion(child: LayoutBuilder(builder: _measure));

  Widget _measure(BuildContext context, BoxConstraints box) {
    final d = displayOf(context);
    final edge = d.roomy
        ? WideColumn.side(context)
        : PortraitDock.edge(box.maxWidth);
    final width = math.min(
      d.roomy
          ? WideColumn.talk(box.maxWidth)
          : d.short
          ? LandscapeDock.limit
          : PortraitDock.limit,
      box.maxWidth - 2 * edge,
    );
    final side = (box.maxWidth - width) / 2;
    final keyboard = MediaQuery.viewInsetsOf(context).bottom > 0;
    final typing = keyboard && goal == 0;
    final dock = typing && !widget.bar && !widget.headed
        ? null
        : widget.dock?.call(desk.fold);
    return BookTint(
      desk.session,
      desk.bookTitle == null
          ? null
          : desk.chat.thread?['book'] as String? ?? desk.chat.book?.id,
      (context, colors) => Stack(
        clipBehavior: Clip.none,
        children: [
          ValueListenableBuilder(
            valueListenable: panel,
            builder: (context, open, _) => open == ComposerPanel.none
                ? const SizedBox.shrink()
                : Positioned.fill(
                    child: GestureDetector(
                      behavior: HitTestBehavior.translucent,
                      onTap: () => panel.value = ComposerPanel.none,
                    ),
                  ),
          ),
          Positioned.fill(
            child: GlassGroup(
              child: Stack(
                clipBehavior: Clip.none,
                children: [
                  if (dock != null)
                    Positioned(
                      key: const ValueKey('workspace-dock'),
                      left: side,
                      width: width,
                      bottom: 0,
                      child: DockYield(
                        motion: Listenable.merge([
                          sway,
                          wide,
                          if (widget.bar) ...[seated, desk.height],
                        ]),
                        turn: () => sway.value,
                        gone: () => typing
                            ? 1
                            : const Interval(0, .62).transform(_focus),
                        player: widget.bar || widget.headed && typing
                            ? () => _held(width, typing: typing)
                            : null,
                        writing: goal == 1,
                        open: showTabs,
                        child: dock,
                      ),
                    ),
                  AnimatedBuilder(
                    animation: Listenable.merge([sway, wide, desk.height]),
                    builder: (context, _) => _composer(
                      context,
                      side,
                      width,
                      box.maxHeight,
                      keyboard,
                    ),
                  ),
                ],
              ),
            ),
          ),
          if (widget.active)
            AnimatedBuilder(
              animation: Listenable.merge([sway, wide, desk.reach]),
              builder: (context, _) => Positioned(
                key: const ValueKey('panels'),
                left:
                    side + (focused || widget.alone ? 0 : PortraitDock.beside),
                right: side,
                bottom:
                    _place(width).bottom +
                    _place(width).height +
                    desk.above.value +
                    10,
                child: ComposerPanels(desk, panel, colors: colors),
              ),
            ),
        ],
      ),
    );
  }

  ({double width, double height, double bottom}) _place(double width) {
    final turn = sway.value;
    final focus = _focus;
    return (
      width: lerpDouble(
        PortraitDock.tabs,
        width - PortraitDock.beside * (1 - focus),
        turn,
      )!,
      height: lerpDouble(PortraitDock.tabs, desk.height.value, turn)!,
      bottom: lerpDouble(0, 6 * (1 - focus), turn)!,
    );
  }

  double _free(double room) => switch (widget) {
    ChatDock(bar: true) when !tight => room - ChatDock.header - ChatDock.over,
    ChatDock(bar: true) || ChatDock(headed: true) => room - ChatDock.header,
    _ => room,
  };

  Widget _composer(
    BuildContext context,
    double side,
    double width,
    double room,
    bool keyboard,
  ) {
    final turn = sway.value;
    widget.live?.buttonShown.value = widget.active && turn > .8;
    if (turn <= 0 || (!widget.active && keyboard)) {
      return const SizedBox.shrink();
    }
    final place = _place(width);
    final height = desk.height.value;
    final inner = math.max(place.width, width - PortraitDock.beside);
    return Positioned(
      key: const ValueKey('composer-glass'),
      right: side,
      width: place.width,
      bottom: place.bottom,
      height: place.height,
      child: GlassSurface(
        radius: lerpDouble(PortraitDock.tabs / 2, UiCorner.menu, turn)!,
        child: Material(
          type: MaterialType.transparency,
          child: Stack(
            children: [
              Positioned(
                key: const ValueKey('composer'),
                right: 0,
                bottom: 0,
                width: inner,
                height: height,
                child: IgnorePointer(
                  ignoring: turn < .8,
                  child: Opacity(
                    opacity: const Interval(.28, .72).transform(turn),
                    child: Composer(
                      desk,
                      width: inner,
                      settled: focused || widget.alone
                          ? width
                          : width - PortraitDock.beside,
                      room: _free(room),
                      clear: widget.bar || widget.headed,
                      panel: panel,
                      talk: widget.talk,
                      live: widget.live,
                    ),
                  ),
                ),
              ),
              if (turn < .5)
                Positioned.fill(
                  child: Opacity(
                    opacity: 1 - turn * 2,
                    child: Center(
                      child: NavigationMark(
                        Icons.search,
                        Tones.of(context).ink,
                        26,
                      ),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
