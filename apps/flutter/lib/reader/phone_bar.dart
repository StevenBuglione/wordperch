import 'dart:async';

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import '../ui/navigation_mark.dart';
import '../ui/phone_tab_fold.dart';
import 'destinations.dart';
import 'dock_scroll.dart';
import 'i18n/language.dart';
import 'landscape_dock.dart';
import 'portrait_dock.dart';

class ScrollingPhoneBar extends StatefulWidget {
  const ScrollingPhoneBar({
    super.key,
    required this.nav,
    required this.dest,
    required this.searching,
    required this.search,
    required this.back,
    this.player,
    this.beside = 0,
    this.fold,
  });

  final double beside;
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
  @override
  void didUpdateWidget(ScrollingPhoneBar old) {
    super.didUpdateWidget(old);
    if (widget.dest != old.dest ||
        widget.searching != old.searching ||
        (widget.player == null) != (old.player == null)) {
      DockScroll.of(context).reset();
    }
  }

  @override
  Widget build(BuildContext context) {
    final scroll = DockScroll.of(context);
    return ValueListenableBuilder(
      valueListenable: scroll.compact,
      child: widget.nav,
      builder: (context, compact, nav) => PhoneBar(
        nav: nav!,
        dest: widget.dest,
        compact:
            compact &&
            widget.player != null &&
            !MediaQuery.accessibleNavigationOf(context),
        restore: scroll.reset,
        searching: widget.searching,
        search: widget.search,
        back: widget.back,
        player: widget.player,
        beside: widget.beside,
        fold: widget.fold,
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
    this.beside = 0,
    this.fold,
  });
  final double beside;
  final ValueNotifier<double>? fold;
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
      beside: beside,
      fold: fold,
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
      end: beside > 0
          ? null
          : (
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
    required this.beside,
    required this.fold,
  });

  final double beside;
  final ValueNotifier<double>? fold;
  final bool compact;
  final Widget Function(double)? player;
  final Widget nav;
  final DockButton start;
  final DockButton? end;

  @override
  State<_ListeningBar> createState() => _ListeningBarState();
}

class _ListeningBarState extends State<_ListeningBar>
    with SingleTickerProviderStateMixin {
  late final _position = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: PortraitDock.duration),
    value: widget.fold?.value ?? (widget.compact ? 1 : 0),
  )..addListener(_tell);
  bool _reduced = false;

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
    if (_position.value != (widget.compact ? 1 : 0)) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _move();
      });
    }
  }

  void _move() {
    if (_reduced) {
      _position.value = widget.compact ? 1 : 0;
    } else {
      unawaited(widget.compact ? _position.forward() : _position.reverse());
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _reduced = MediaQuery.disableAnimationsOf(context);
    if (_reduced) _position.value = widget.compact ? 1 : 0;
  }

  @override
  void didUpdateWidget(_ListeningBar oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.compact == oldWidget.compact) return;
    _move();
  }

  @override
  void dispose() {
    _position.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, bounds) => AnimatedBuilder(
      animation: _position,
      child: widget.nav,
      builder: (context, nav) {
        final player = widget.player;
        final t = player == null ? 0.0 : _position.value;
        final shrink = PortraitDock.narrow.transform(t);
        if (displayOf(context).short) {
          return _LandscapeBar(
            nav: nav!,
            mini: player?.call(shrink),
            start: widget.start,
            end: widget.end,
            progress: shrink,
            span: LandscapeDock.width(bounds.maxWidth),
          );
        }
        final at = PortraitDock.player(bounds.maxWidth, t);
        return SizedBox(
          height: player == null ? PortraitDock.tabs : PortraitDock.expanded,
          child: Stack(
            clipBehavior: Clip.none,
            children: [
              Positioned(
                left: 0,
                right: widget.beside,
                bottom: 0,
                child: PhoneTabFold(
                  start: widget.start,
                  end: widget.end,
                  progress: t,
                  diameter: PortraitDock.height,
                  height: PortraitDock.tabs,
                  child: nav!,
                ),
              ),
              if (player != null)
                Positioned(
                  bottom: at.bottom,
                  left: at.inset,
                  right: at.inset,
                  child: player(shrink),
                ),
            ],
          ),
        );
      },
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
  });
  final Widget nav;
  final Widget? mini;
  final DockButton start;
  final DockButton? end;
  final double progress, span;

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
      child: Opacity(
        opacity: fade,
        child: GlassSurface.dock(
          child: Press(
            button.title,
            button.open,
            SizedBox.square(
              dimension: PortraitDock.height,
              child: Center(
                child: NavigationMark(
                  button.icon,
                  button.selected
                      ? GlassSurface.selection(context)
                      : Tones.of(context).ink,
                  25,
                ),
              ),
            ),
          ),
        ),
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
                  child: Opacity(
                    opacity: 1 - exit,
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
              if (end case final end?)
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
