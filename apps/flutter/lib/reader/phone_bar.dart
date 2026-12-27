import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/navigation_mark.dart';
import '../ui/phone_tab_places.dart';
import '../ui/phone_tabs.dart';
import 'destinations.dart';
import 'dock_push.dart';
import 'dock_scroll.dart';
import 'i18n/language.dart';
import 'landscape_dock.dart';
import 'portrait_dock.dart';
import 'step_aside.dart';

class ScrollingPhoneBar extends StatefulWidget {
  const ScrollingPhoneBar({
    super.key,
    required this.nav,
    required this.dest,
    required this.searching,
    required this.search,
    required this.back,
    this.player,
    this.fold,
    this.aside,
  });

  final PlayerAside? aside;
  final ValueNotifier<double>? fold;
  final Widget nav;
  final Destination dest;
  final bool searching;
  final VoidCallback search, back;
  final Widget Function(double)? player;

  @override
  State<ScrollingPhoneBar> createState() => _ScrollingPhoneBar();
}

class _ScrollingPhoneBar extends State<ScrollingPhoneBar> {
  late Listenable? _asks = _listen();

  bool _whole() => widget.aside?.now ?? false;

  Listenable? _listen() => widget.aside?.asks?..addListener(_left);

  void _left() {
    if (!_whole() && !(ModalRoute.of(context)?.isCurrent ?? true)) {
      DockScroll.of(context).reset();
    }
  }

  @override
  void dispose() {
    _asks?.removeListener(_left);
    super.dispose();
  }

  @override
  void didUpdateWidget(ScrollingPhoneBar old) {
    super.didUpdateWidget(old);
    _asks?.removeListener(_left);
    _asks = _listen();
    if (widget.dest != old.dest ||
        widget.searching != old.searching ||
        (widget.player == null) != (old.player == null)) {
      DockScroll.of(context).reset();
    }
  }

  @override
  Widget build(BuildContext context) {
    final scroll = DockScroll.of(context)..whole = _whole;
    return ListenableBuilder(
      listenable: Listenable.merge([scroll.compact, _asks]),
      child: widget.nav,
      builder: (context, nav) => PhoneBar(
        nav: nav!,
        dest: widget.dest,
        compact: scroll.folded && !MediaQuery.accessibleNavigationOf(context),
        restore: scroll.reset,
        searching: widget.searching,
        search: widget.search,
        back: widget.back,
        player: widget.player,
        fold: widget.fold,
        squeeze: scroll.squeeze,
      ),
    );
  }
}

class PhoneBar extends StatelessWidget {
  const PhoneBar({
    super.key,
    required this.nav,
    required this.dest,
    required this.compact,
    required this.restore,
    required this.searching,
    required this.search,
    required this.back,
    this.player,
    this.fold,
    this.squeeze,
  });
  final ValueNotifier<double>? fold;
  final ValueListenable<double>? squeeze;
  final Widget nav;
  final Widget Function(double)? player;
  final Destination dest;
  final bool compact, searching;
  final VoidCallback restore, search, back;
  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return _ListeningBar(
      compact: compact,
      player: player,
      fold: fold,
      squeeze: squeeze,
      nav: nav,
      start: searching
          ? (
              title: w.commonBack,
              icon: Icons.arrow_back_ios_new,
              open: back,
              selected: false,
            )
          : (
              title: w.settingsNavigation,
              icon: dest.icon,
              open: restore,
              selected: true,
            ),
      end: (
        title: w.appTabSearch,
        icon: Icons.search,
        selected: searching,
        open: () {
          restore();
          search();
        },
      ),
    );
  }
}

class _ListeningBar extends StatefulWidget {
  const _ListeningBar({
    required this.compact,
    required this.player,
    required this.nav,
    required this.start,
    required this.end,
    required this.fold,
    required this.squeeze,
  });

  final ValueListenable<double>? squeeze;
  final ValueNotifier<double>? fold;
  final bool compact;
  final Widget Function(double)? player;
  final Widget nav;
  final DockButton start;
  final DockButton end;

  @override
  State<_ListeningBar> createState() => _ListeningBarState();
}

class _ListeningBarState extends State<_ListeningBar>
    with TickerProviderStateMixin {
  late final _position = AnimationController.unbounded(
    vsync: this,
    value: widget.fold?.value ?? (widget.compact ? 1 : 0),
  )..addListener(_tell);
  late final _squeeze = AnimationController.unbounded(vsync: this, value: 0);
  final _down = DockDown();
  bool _reduced = false;

  void _press() {
    final to = widget.squeeze?.value ?? 0;
    if (_reduced || to > 0) {
      _squeeze.value = _reduced ? 0 : to;
    } else {
      _squeeze.spring(0, UiSpring.turn, still: false);
    }
  }

  void _tell() {
    final fold = widget.fold;
    if (fold == null) return;
    if (SchedulerBinding.instance.schedulerPhase !=
        SchedulerPhase.persistentCallbacks) {
      fold.value = _position.value;
      return;
    }
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) fold.value = _position.value;
    });
  }

  @override
  void initState() {
    super.initState();
    widget.squeeze?.addListener(_press);
    if (_position.value != (widget.compact ? 1 : 0)) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _move();
      });
    }
  }

  void _move() =>
      _position.spring(widget.compact ? 1 : 0, UiSpring.fold, still: _reduced);

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _reduced = MediaQuery.disableAnimationsOf(context);
    if (_reduced) _position.value = widget.compact ? 1 : 0;
  }

  @override
  void didUpdateWidget(_ListeningBar oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.squeeze != oldWidget.squeeze) {
      oldWidget.squeeze?.removeListener(_press);
      widget.squeeze?.addListener(_press);
    }
    if (widget.compact == oldWidget.compact) return;
    _move();
  }

  @override
  void dispose() {
    widget.squeeze?.removeListener(_press);
    _squeeze.dispose();
    _position.dispose();
    _down.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => DockPush(
    _down,
    child: displayOf(context).short ? _landscape(context) : _portrait(context),
  );

  Widget _landscape(BuildContext context) {
    final yielding = DockYield.of(context);
    return LayoutBuilder(
      builder: (context, bounds) => AnimatedBuilder(
        animation: Listenable.merge([_position, yielding?.motion]),
        child: widget.nav,
        builder: (context, nav) {
          final player = widget.player;
          final shrink = player == null
              ? 0.0
              : PortraitDock.shrink(_position.value.clamp(0, 1));
          final turn = (yielding?.turn() ?? 0).clamp(0.0, 1.0);
          final left = 1 - const Interval(0, .42).transform(turn);
          final held = player == null ? null : yielding?.player?.call();
          if (held != null && held.lifted == 1 && held.over == 0) {
            return Center(
              heightFactor: 1,
              child: SizedBox(
                width: LandscapeDock.limit / 2,
                child: player!(0),
              ),
            );
          }
          final tucked =
              const Interval(.42, 1).transform(turn) *
              (1 - (yielding?.gone() ?? 0));
          return Stack(
            alignment: AlignmentDirectional.centerStart,
            children: [
              if (left > 0 || held != null)
                IgnorePointer(
                  ignoring: left < 1,
                  child: HeldOut(
                    left,
                    child: _LandscapeBar(
                      nav: nav!,
                      mini: player?.call(shrink),
                      start: widget.start,
                      end: widget.end,
                      progress: shrink,
                      shown: left,
                      span: LandscapeDock.width(bounds.maxWidth),
                    ),
                  ),
                ),
              if (tucked > 0 && yielding != null)
                IgnorePointer(
                  ignoring: tucked < .5,
                  child: GlassFade(
                    tucked,
                    child: _DockCircle((
                      title: context.words.composerShowTabs,
                      icon: widget.start.icon,
                      open: yielding.open,
                      selected: true,
                    ), PortraitDock.composer),
                  ),
                ),
            ],
          );
        },
      ),
    );
  }

  Widget _portrait(BuildContext context) {
    final yielding = DockYield.of(context);
    final player = widget.player;
    double turn() => yielding?.turn() ?? 0;
    final motion = Listenable.merge([_position, yielding?.motion]);
    PhoneTabPlaces places(double width) {
      final t = _position.value, writing = turn();
      final row = PortraitDock.row(width, t);
      final tucked = PortraitDock.shrink(writing);
      final gone = yielding?.gone() ?? 0;
      return PhoneTabPlaces(
        row: Rect.lerp(row, PortraitDock.tucked, tucked)!.deflate(18 * gone),
        full: width - PortraitDock.lift,
        search: writing > 0 || gone == 1 ? null : PortraitDock.search(width, t),
        folded: 1 - (1 - PortraitDock.gather(t)) * (1 - tucked),
        presence: 1 - gone,
        melt: math.max(PortraitDock.melt(t), PortraitDock.melt(writing)),
      );
    }

    final rides = player == null ? null : yielding?.player;
    double high() => player == null
        ? PortraitDock.tabs
        : math.max(
            PortraitDock.expanded,
            (rides?.call().over ?? 0) + PortraitDock.height,
          );
    return GlassGroup(
      child: AnimatedBuilder(
        animation: Listenable.merge([
          _squeeze,
          if (rides != null) yielding?.motion,
        ]),
        builder: (context, bar) {
          final tall = high();
          return Transform.scale(
            scale: 1 - (1 - PortraitDock.squeezed) * _squeeze.value,
            alignment: Alignment(0, 1 - PortraitDock.tabs / tall),
            child: SizedBox(height: tall, child: bar),
          );
        },
        child: Stack(
          clipBehavior: Clip.none,
          children: [
            ValueListenableBuilder(
              valueListenable: _down,
              builder: (context, down, tabs) => Positioned(
                left: 0,
                right: 0,
                bottom: -down,
                height: PortraitDock.tabs,
                child: tabs!,
              ),
              child: PhoneTabFold(
                motion: motion,
                places: places,
                start: yielding == null || !yielding.writing
                    ? widget.start
                    : (
                        title: context.words.composerShowTabs,
                        icon: widget.start.icon,
                        open: yielding.open,
                        selected: true,
                      ),
                child: widget.nav,
              ),
            ),
            if (player != null)
              AnimatedBuilder(
                animation: motion,
                builder: (context, _) {
                  final t = _position.value;
                  final at = PortraitDock.player(t);
                  if (rides?.call() case final held?) {
                    final up = held.lifted, rest = 1 - up;
                    return Positioned(
                      bottom: at.bottom * rest + held.over * up,
                      left: at.inset * rest,
                      right: at.inset * rest,
                      child: HeldOut(
                        held.shown,
                        child: player(
                          (PortraitDock.narrow(t) * rest).clamp(0.0, 1.0),
                        ),
                      ),
                    );
                  }
                  final left = 1 - const Interval(0, .42).transform(turn());
                  return Positioned(
                    bottom: at.bottom - 10 * (1 - left),
                    left: at.inset,
                    right: at.inset,
                    child: left <= 0
                        ? const SizedBox.shrink()
                        : IgnorePointer(
                            ignoring: left < 1,
                            child: GlassFade(
                              left,
                              child: player(
                                PortraitDock.narrow(t).clamp(0.0, 1.0),
                              ),
                            ),
                          ),
                  );
                },
              ),
          ],
        ),
      ),
    );
  }
}

typedef DockPlayer = ({double lifted, double over, double shown});

class DockYield extends InheritedWidget {
  const DockYield({
    required this.motion,
    required this.turn,
    required this.gone,
    required this.open,
    required this.writing,
    required super.child,
    this.player,
    super.key,
  });
  final Listenable motion;
  final double Function() turn, gone;
  final DockPlayer Function()? player;
  final VoidCallback open;
  final bool writing;

  static DockYield? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<DockYield>();

  @override
  bool updateShouldNotify(DockYield old) =>
      old.writing != writing || (old.player == null) != (player == null);
}

class _DockCircle extends StatelessWidget {
  const _DockCircle(this.button, this.size);
  final DockButton button;
  final double size;

  @override
  Widget build(BuildContext context) => GlassSurface.dock(
    child: Press(
      button.title,
      button.open,
      SizedBox.square(
        dimension: size,
        child: Center(
          child: NavigationMark(
            button.icon,
            button.selected ? chosenTabColor(context) : Tones.of(context).ink,
            25,
          ),
        ),
      ),
    ),
  );
}

class _LandscapeBar extends StatelessWidget {
  const _LandscapeBar({
    required this.nav,
    required this.mini,
    required this.start,
    required this.end,
    required this.progress,
    required this.span,
    this.shown = 1,
  });
  final Widget nav;
  final Widget? mini;
  final DockButton start;
  final DockButton end;
  final double progress, span, shown;

  @override
  Widget build(BuildContext context) {
    final player = mini;
    if (player == null) {
      return Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 614),
          child: nav,
        ),
      );
    }
    final dock = LandscapeDock.player(span);
    final space = span - dock;
    final margin = space * progress / 2;
    final fade = const Interval(.36, .86).transform(progress);
    final exit = const Interval(0, .46).transform(progress);
    Widget action(DockButton button) => IgnorePointer(
      ignoring: fade < .5,
      child: GlassFade(
        fade * shown,
        child: _DockCircle(button, PortraitDock.height),
      ),
    );
    return Center(
      child: SizedBox(
        width: span,
        height: 52,
        child: Stack(
          alignment: AlignmentDirectional.centerStart,
          children: [
            if (exit < 1)
              PositionedDirectional(
                start: 0,
                width: space - LandscapeDock.gap,
                child: IgnorePointer(
                  ignoring: exit > .5,
                  child: GlassFade(
                    (1 - exit) * shown,
                    child: Transform.scale(
                      scale: 1 - exit * .5,
                      alignment: AlignmentDirectional.centerStart,
                      child: nav,
                    ),
                  ),
                ),
              ),
            if (fade > 0) ...[
              PositionedDirectional(
                start: space - margin - LandscapeDock.gap - PortraitDock.height,
                child: action(start),
              ),
              PositionedDirectional(
                end: margin - LandscapeDock.gap - PortraitDock.height,
                child: action(end),
              ),
            ],
            PositionedDirectional(
              key: const ValueKey('landscape-player'),
              end: margin,
              width: dock,
              child: player,
            ),
          ],
        ),
      ),
    );
  }
}
