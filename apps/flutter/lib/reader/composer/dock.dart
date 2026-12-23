import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/navigation_mark.dart';
import '../../ui/phone_tab_fold.dart';
import '../dock_scroll.dart';
import '../i18n/language.dart';
import '../live/talk.dart';
import '../portrait_dock.dart';
import '../side_button.dart';
import 'book_tint.dart';
import 'composer.dart';
import 'desk.dart';
import 'panels.dart';
import 'write_button.dart';

class ChatDock extends StatefulWidget {
  const ChatDock(
    this.desk, {
    required this.active,
    required this.tabs,
    required this.dock,
    required this.labels,
    required this.safeBottom,
    required this.talk,
    this.live,
    this.player,
    this.side,
    super.key,
  });
  final DockButton? side;
  final ChatDesk desk;
  final bool active, labels;
  final double safeBottom;
  final List<DockButton> tabs;
  final Widget? Function(double beside, ValueNotifier<double> fold) dock;
  final Widget Function(double collapse)? player;
  final VoidCallback? talk;
  final LiveTalk? live;
  bool get alone => tabs.isEmpty;

  @override
  State<ChatDock> createState() => _ChatDockState();
}

class _ChatDockState extends State<ChatDock> with TickerProviderStateMixin {
  static const away = -.32;
  late final sway = AnimationController(
    vsync: this,
    lowerBound: away,
    upperBound: 1,
    value: widget.active
        ? 1
        : widget.side == null
        ? away
        : 0,
  );
  late final wide = AnimationController(
    vsync: this,
    value: widget.desk.focus.hasFocus ? 1 : 0,
  );
  bool pulling = false;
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
  }

  @override
  void dispose() {
    desk
      ..writing.removeListener(_settle)
      ..focus.removeListener(_settle)
      ..pull.removeListener(_pulled);
    sway.dispose();
    wide.dispose();
    super.dispose();
  }

  double get _goal => !widget.active
      ? (widget.side == null ? away : 0)
      : desk.writing.value || widget.alone
      ? 1
      : 0;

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

  void _settle() {
    if (!mounted) return;
    final still = MediaQuery.disableAnimationsOf(context);
    final next = _goal;
    if (next != goal) {
      if (next == 0 && sway.value > .5) _unfold();
      pulling = false;
      goal = next;
      if (next == 0) panel.value = ComposerPanel.none;
      final distance = (sway.value - next).abs();
      unawaited(
        sway.animateTo(
          next,
          duration: still
              ? Duration.zero
              : Duration(milliseconds: (240 + 230 * distance).round()),
          curve: const Cubic(.32, .72, 0, 1),
        ),
      );
    }
    final on = desk.focus.hasFocus;
    if (on != focused) {
      focused = on;
      unawaited(
        wide.animateTo(
          on ? 1 : 0,
          duration: still ? Duration.zero : const Duration(milliseconds: 320),
          curve: const Cubic(.32, .72, 0, 1),
        ),
      );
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
    final edge = PortraitDock.edge(box.maxWidth);
    final width = math.min(440.0, box.maxWidth - 2 * edge);
    final side = (box.maxWidth - width) / 2;
    final settled = focused || widget.alone ? width : width - 58;
    return BookTint(
      desk.session,
      desk.bookTitle == null
          ? null
          : desk.chat.thread?['book'] as String? ?? desk.chat.book?.id,
      (context, colors) => AnimatedBuilder(
        animation: Listenable.merge([sway, wide, desk.fold, desk.height]),
        builder: (context, _) => _stage(context, side, width, settled, colors),
      ),
    );
  }

  Widget _stage(
    BuildContext context,
    double side,
    double width,
    double settled,
    CoverTint colors,
  ) {
    final v = sway.value;
    final present = ((v - away) / -away).clamp(0.0, 1.0);
    final turn = v.clamp(0.0, 1.0);
    final focus = widget.alone ? 1.0 : Curves.easeOut.transform(wide.value);
    final height = desk.height.value;
    final low = math.min(50.0, height);
    final grown = lerpDouble(50, height, turn)!;
    final folded = PortraitDock.narrow.transform(desk.fold.value) * (1 - turn);
    final tuck = PortraitDock.inset * folded;
    widget.live?.buttonShown.value = widget.active && v > .8;
    widget.live?.writeShown.value = widget.active && v < .2 && present > .8;
    final compose = lerpDouble(50 - 2 * folded, width - 58 + 58 * focus, turn)!;
    final bottom = lerpDouble(6 + folded, lerpDouble(6, 0, focus)!, turn)!;
    final keyboard = MediaQuery.viewInsetsOf(context).bottom > 0;
    final leaving = 1 - const Interval(0, .42).transform(turn);
    final at = PortraitDock.player(width, desk.fold.value);
    final dock = v <= 0 ? widget.dock(58 * present, desk.fold) : null;
    return Stack(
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
        if (dock != null)
          Positioned(
            key: const ValueKey('workspace-dock'),
            left: side,
            width: width,
            bottom: 0,
            child: dock,
          ),
        if (widget.player case final player?
            when turn > 0 && leaving > 0 && !(keyboard && goal == 1))
          Positioned(
            key: const ValueKey('leaving-player'),
            left: side + at.inset,
            width: width - 2 * at.inset,
            bottom: at.bottom - 10 * (1 - leaving),
            child: IgnorePointer(
              child: Opacity(
                opacity: leaving,
                child: player(PortraitDock.narrow.transform(desk.fold.value)),
              ),
            ),
          ),
        if (turn > 0 && focus < .62)
          Positioned(
            key: const ValueKey('folded-tabs'),
            left: side + tuck,
            bottom: 0,
            width: width - 58,
            height: PortraitDock.tabs,
            child: IgnorePointer(
              ignoring: focus > .2,
              child: Transform.translate(
                offset: Offset(46 * focus, 0),
                child: Transform.scale(
                  scale: 1 - .7 * focus,
                  alignment: AlignmentDirectional.centerStart.resolve(
                    Directionality.of(context),
                  ),
                  child: _FoldedTabs(
                    tabs: widget.tabs,
                    labels: widget.labels,
                    turn: 1 - (1 - turn) * (1 - desk.fold.value),
                    width: width - 58,
                    open: showTabs,
                  ),
                ),
              ),
            ),
          ),
        if (present > .02)
          Positioned(
            key: const ValueKey('composer-glass'),
            right: side + tuck,
            width: compose,
            bottom: bottom,
            height: turn == 0 ? compose : lerpDouble(50, grown, present),
            child: Transform.scale(
              scale: Curves.easeOut.transform(present),
              child: GlassSurface(
                radius: math.min(25 + (grown - low) * .06, 28),
                child: Material(
                  type: MaterialType.transparency,
                  child: Stack(
                    children: [
                      if (turn > 0)
                        Positioned(
                          key: const ValueKey('composer'),
                          right: 0,
                          bottom: 0,
                          width: math.max(compose, width - 58),
                          height: height,
                          child: IgnorePointer(
                            ignoring: turn < .8,
                            child: Opacity(
                              opacity: const Interval(.28, .72).transform(turn),
                              child: Composer(
                                desk,
                                width: math.max(compose, width - 58),
                                settled: settled,
                                panel: panel,
                                talk: widget.talk,
                                live: widget.live,
                              ),
                            ),
                          ),
                        ),
                      if (turn < .5)
                        Positioned(
                          key: const ValueKey('write'),
                          right: 0,
                          bottom: 0,
                          width: 50 - 2 * folded,
                          height: 50 - 2 * folded,
                          child: Opacity(
                            opacity: 1 - turn * 2,
                            child: switch (widget.side) {
                              final side? when !widget.active => SideMark(side),
                              _ => WriteButton(desk, widget.live),
                            },
                          ),
                        ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        if (widget.active)
          Positioned(
            key: const ValueKey('panels'),
            left: side + (focused || widget.alone ? 0 : 58),
            right: side,
            bottom: bottom + grown + 10,
            child: ComposerPanels(desk, panel, colors: colors),
          ),
      ],
    );
  }
}

class _FoldedTabs extends StatelessWidget {
  const _FoldedTabs({
    required this.tabs,
    required this.labels,
    required this.turn,
    required this.width,
    required this.open,
  });
  final List<DockButton> tabs;
  final bool labels;
  final double turn, width;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    const dock = PortraitDock.tabs;
    final tone = Tones.of(context);
    final count = tabs.length;
    final selected = tabs.indexWhere((tab) => tab.selected);
    final chosen = selected < 0 ? 0 : selected;
    final gutter = ((width - 8 - 44 * count) / 2).clamp(0.0, 5.0);
    final unit = (width - 8 - 2 * gutter) / count;
    double center(int i) => 4 + gutter + unit * (i + .5);
    final shrink = math.min(1.0, turn * 1.08);
    final clear = const Interval(.08, .58).transform(turn);
    final pill = lerpDouble(width, 50, shrink)!;
    final tall = lerpDouble(dock, 50, shrink)!;
    final rise = (dock - tall) / 2;
    final large = MediaQuery.textScalerOf(context).scale(1) <= 1.5
        ? 28.0
        : 24.0;
    final mark = lerpDouble(large, 24, shrink)!;
    final x = lerpDouble(center(chosen), 25, shrink)!;
    final lift = labels ? 6.25 * (1 - shrink) : 0.0;
    final lens = lerpDouble(unit + gutter * 1.6, 50, shrink)!;
    final lensTall = lerpDouble(dock - 8, 50, shrink)!;
    final tint = GlassSurface.selection(context);
    Widget label(String title, Color color, {bool bold = false}) =>
        MediaQuery.withClampedTextScaling(
          maxScaleFactor: (unit / 52).clamp(1.0, 1.35),
          child: FittedBox(
            fit: BoxFit.scaleDown,
            child: text(
              title,
              10.5,
              weight: bold ? FontWeight.w600 : FontWeight.w500,
              height: 1.1,
              color: color,
              lines: 1,
            ),
          ),
        );
    return Semantics(
      container: true,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          PositionedDirectional(
            start: 0,
            top: rise,
            width: pill,
            height: tall,
            child: Press(
              context.words.composerShowTabs,
              open,
              const GlassSurface.dock(child: SizedBox.expand()),
              grow: false,
            ),
          ),
          PositionedDirectional(
            start: x - lens / 2,
            top: (dock - lensTall) / 2,
            width: lens,
            height: lensTall,
            child: IgnorePointer(
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: tone == Tones.phoneDark
                      ? Color.lerp(
                          const Color(0x9112161c),
                          const Color(0x24000000),
                          shrink,
                        )
                      : Colors.white.withValues(
                          alpha: tone == Tones.paper ? 1 - shrink : 0,
                        ),
                  borderRadius: BorderRadius.circular(64),
                ),
              ),
            ),
          ),
          if (clear < 1)
            for (final (i, tab) in tabs.indexed)
              if (i != chosen)
                PositionedDirectional(
                  start: center(i) - unit / 2 - (center(i) - 25) * shrink * .34,
                  width: unit,
                  top: 4,
                  height: dock - 8,
                  child: IgnorePointer(
                    child: Opacity(
                      opacity: 1 - clear,
                      child: Transform.scale(
                        scale: 1 - .16 * clear,
                        child: Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          spacing: 1,
                          children: [
                            NavigationMark(tab.icon, tone.ink, large),
                            if (labels) label(tab.title, tone.ink),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
          PositionedDirectional(
            start: x - unit / 2,
            width: unit,
            top: dock / 2 - mark / 2 - lift,
            child: IgnorePointer(
              child: Column(
                children: [
                  NavigationMark(tabs[chosen].icon, tint, mark),
                  if (labels && clear < 1)
                    Padding(
                      padding: const EdgeInsets.only(top: 1),
                      child: Opacity(
                        opacity: 1 - clear,
                        child: label(tabs[chosen].title, tint, bold: true),
                      ),
                    ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}
