import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/navigation_mark.dart';
import '../../ui/phone_tab_fold.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../live/talk.dart';
import '../live/voice_mark.dart';
import '../portrait_dock.dart';
import 'book_tint.dart';
import 'composer.dart';
import 'desk.dart';
import 'panels.dart';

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
    this.back,
    this.call,
    this.listed = false,
    this.through = false,
    super.key,
  });
  final ChatDesk desk;
  final bool active, labels;
  final double safeBottom;
  final List<DockButton> tabs;
  final Widget? Function(double presence) dock;
  final VoidCallback? talk;
  final LiveTalk? live;
  final Widget? back, call;
  final bool listed, through;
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
    value: widget.active ? 1 : away,
  );
  late final wide = AnimationController(
    vsync: this,
    value: widget.desk.focus.hasFocus ? 1 : 0,
  );
  late final shelf = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 280),
    value: _shelved ? 1 : 0,
  );
  bool rising = false, pulling = false;
  Widget? kept;
  bool get _shelved => widget.listed && (widget.call ?? widget.back) != null;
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
    shelf.dispose();
    sway.dispose();
    wide.dispose();
    super.dispose();
  }

  double get _goal => !widget.active
      ? away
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
      setState(() => rising = widget.back != null && widget.call == null);
    }
    sway.value = at;
  }

  void _settle() {
    if (!mounted) return;
    final still = MediaQuery.disableAnimationsOf(context);
    final next = _goal;
    if (_shelved != (shelf.status.isForwardOrCompleted)) {
      if (_shelved && sway.value > 0 && widget.through && !still) {
        shelf.value = 1;
      } else {
        unawaited(_shelved ? shelf.forward() : shelf.reverse());
      }
    }
    if (next != goal) {
      if (!pulling) {
        rising =
            widget.through &&
            widget.back != null &&
            widget.call == null &&
            (next == 0 ? widget.listed : shelf.value > .5);
      }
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
        animation: Listenable.merge([sway, wide, shelf, desk.height]),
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
    final lifts = rising && turn > 0 && widget.back != null;
    final from = lifts ? PortraitDock.height : 50.0;
    final grown = lerpDouble(from, height, turn)!;
    widget.live?.buttonShown.value = widget.active && v > .8;
    widget.live?.writeShown.value =
        widget.active &&
        v < .2 &&
        present > .8 &&
        !(widget.listed && widget.call != null);
    final compose = lerpDouble(
      lifts ? width : 50,
      width - 58 + 58 * focus,
      turn,
    )!;
    final bottom = lerpDouble(
      lifts ? PortraitDock.lift : 6,
      lerpDouble(6, 0, focus)!,
      turn,
    )!;
    if (turn == 0 && widget.listed) kept = widget.call ?? widget.back;
    final keyboard = MediaQuery.viewInsetsOf(context).bottom > 0;
    final shown = lifts || keyboard
        ? 0.0
        : Curves.easeOut.transform(shelf.value) *
              present *
              (1 - const Interval(0, .5).transform(turn));
    final dock = v <= 0 ? widget.dock(1 - present) : null;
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
            width: width - 58 * present,
            bottom: 0,
            child: dock,
          ),
        if (turn > 0 && focus < .62)
          Positioned(
            key: const ValueKey('folded-tabs'),
            left: side,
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
                    turn: turn,
                    width: width - 58,
                    open: showTabs,
                  ),
                ),
              ),
            ),
          ),
        if (shown > 0 && kept != null)
          Positioned(
            key: const ValueKey('return-bar'),
            left: side,
            width: width,
            bottom: PortraitDock.lift - 10 * (1 - shown),
            height: PortraitDock.height,
            child: IgnorePointer(
              ignoring: shown < .6,
              child: Opacity(
                opacity: shown,
                child: widget.call != null && turn == 0
                    ? kept
                    : GlassSurface.dock(captioned: true, child: kept!),
              ),
            ),
          ),
        if (lifts && turn < .6)
          Positioned(
            key: const ValueKey('write-again'),
            right: side,
            bottom: 6,
            width: 50,
            height: 50,
            child: IgnorePointer(
              child: Transform.scale(
                scale: 1 - const Interval(0, .6).transform(turn),
                child: const GlassSurface(
                  child: Center(child: WpGlyph(Icons.edit_outlined, size: 22)),
                ),
              ),
            ),
          ),
        if (present > .02)
          Positioned(
            key: const ValueKey('composer-glass'),
            right: side,
            width: compose,
            bottom: bottom,
            height: lifts ? grown : lerpDouble(50, grown, present),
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
                              opacity: Interval(
                                lifts ? .34 : .28,
                                .72,
                              ).transform(turn),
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
                      if (lifts && turn < .5)
                        Positioned(
                          key: const ValueKey('return'),
                          left: 0,
                          right: 0,
                          top: 0,
                          height: PortraitDock.height,
                          child: IgnorePointer(
                            child: Opacity(
                              opacity:
                                  1 - const Interval(0, .3).transform(turn),
                              child: widget.back,
                            ),
                          ),
                        ),
                      if (!lifts && turn < .5)
                        Positioned(
                          key: const ValueKey('write'),
                          right: 0,
                          bottom: 0,
                          width: 50,
                          height: 50,
                          child: Opacity(
                            opacity: 1 - turn * 2,
                            child: ListenableBuilder(
                              key: widget.live?.writeButton,
                              listenable: widget.live ?? desk.writing,
                              builder: (context, _) {
                                final live = widget.live;
                                final calling =
                                    (live?.active ?? false) &&
                                    !(widget.listed && widget.call != null);
                                final ink = Tones.of(context).ink;
                                return Press(
                                  calling
                                      ? context.words.composerExpand
                                      : context.words.composerWrite,
                                  () {
                                    if (calling) return live!.expand();
                                    desk.writing.value = true;
                                    desk.focus.requestFocus();
                                  },
                                  Center(
                                    child: calling
                                        ? VoiceMark(live!.motion, ink)
                                        : WpGlyph(
                                            Icons.edit_outlined,
                                            size: 22,
                                            color: ink,
                                          ),
                                  ),
                                  grow: false,
                                );
                              },
                            ),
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
