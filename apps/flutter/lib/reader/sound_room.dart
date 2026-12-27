import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/adaptive.dart';
import 'composer/listening_capsule.dart';
import 'composer/music_capsule.dart';
import 'landscape_dock.dart';
import 'portrait_dock.dart';
import 'sound_host.dart';
import 'still_heard.dart';
import 'watch/film_capsule.dart';

class SoundRoom extends StatefulWidget {
  const SoundRoom(this.child, {this.root = false, super.key});
  final Widget child;
  final bool root;

  static double takenOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<_Room>()?.taken ?? 0;

  @override
  State<SoundRoom> createState() => _SoundRoomState();
}

class _SoundRoomState extends State<SoundRoom> {
  static const _small = 96.0;
  final _bar = GlobalKey(), _page = GlobalKey();
  final _controls = <Object>{};
  late final SoundHostState? _host =
      context.getInheritedWidgetOfExactType<_Room>() == null
      ? SoundHost.of(context)
      : null;
  StillHeard? _heard, _tune;
  SoundDesk? _desk;
  bool _bare = false, _asked = false, _shown = false, _follows = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    if (_host != null && !_follows) _follow();
    _look();
  }

  void _follow() {
    _follows = true;
    _host!.desk.addListener(_seated);
    _host.music.addListener(_tuned);
    _seated();
    _tuned();
  }

  void _seated() {
    _drop();
    final desk = _desk = _host!.desk.value;
    if (desk == null) return _look();
    final sounding = desk.session.sounding;
    _heard = StillHeard(sounding.changes, () => sounding.plays, watching: _bare)
      ..addListener(_look);
    desk.session.filmRun.addListener(_look);
    desk.calling.addListener(_look);
    _look();
  }

  void _drop() {
    final desk = _desk;
    _desk = null;
    desk?.session.filmRun.removeListener(_look);
    desk?.calling.removeListener(_look);
    _heard?.dispose();
    _heard = null;
  }

  void _tuned() {
    _tune?.dispose();
    final music = _host!.music.value;
    _tune = music == null
        ? null
        : (StillHeard(music, () => music.playing, watching: _bare)
            ..addListener(_look));
    _look();
  }

  bool get _plays {
    final desk = _desk;
    if (!_bare || (desk?.calling.value ?? false)) return false;
    return desk?.session.filmRun.value != null ||
        (_heard?.value ?? false) ||
        (_tune?.value ?? false);
  }

  void _look() {
    if (_host == null || _asked) return;
    _asked = true;
    SchedulerBinding.instance
      ..addPostFrameCallback((_) {
        _asked = false;
        if (!mounted || !TickerMode.valuesOf(context).enabled) return;
        _bare = _controls.isEmpty;
        _heard?.watching = _bare;
        _tune?.watching = _bare;
        final plays = _plays;
        if (plays || plays != _shown) setState(() => _shown = plays);
      })
      ..ensureVisualUpdate();
  }

  void tell(Object control, {required bool shown}) {
    final changed = shown ? _controls.add(control) : _controls.remove(control);
    if (changed) _look();
  }

  @override
  void dispose() {
    if (_host != null) {
      _host.desk.removeListener(_seated);
      _host.music.removeListener(_tuned);
    }
    _drop();
    _tune?.dispose();
    super.dispose();
  }

  Widget? _playing(BuildContext context, {required bool small}) {
    final desk = _desk;
    if (!_shown) return null;
    if (small && desk != null) {
      if (desk.session.filmRun.value case final run?) return FilmCapsule(run);
      final item = desk.session.sounding.item.value;
      if (item != null && (_heard?.value ?? false)) {
        return ListeningCapsule(desk.session, item);
      }
    }
    if (desk != null &&
        (desk.session.filmRun.value != null || (_heard?.value ?? false))) {
      return desk.bar(context, key: _bar)?.atCollapse(0);
    }
    final music = _host?.music.value;
    return music != null && (_tune?.value ?? false)
        ? Center(child: MusicCapsule(music))
        : null;
  }

  @override
  Widget build(BuildContext context) {
    final display = displayOf(context);
    if (_host == null || !display.mobile) return widget.child;
    final around = MediaQuery.of(context);
    final keys = around.viewInsets.bottom, safe = around.padding.bottom;
    final beside = display.short && keys > 0;
    final bar = _playing(context, small: beside);
    final height = display.short ? 50.0 : PortraitDock.height;
    final floor = widget.root
        ? 0.0
        : keys > 0
        ? keys + LandscapeDock.bottom
        : display.short
        ? math.max(LandscapeDock.inset, safe)
        : PortraitDock.floor(safe);
    final taken = bar == null || beside
        ? 0.0
        : floor + height + PortraitDock.gap;
    final aside = around.padding.right + _small + PortraitDock.gap;
    final edge = display.short ? UiEdge.page : PortraitDock.edge(display.w);
    return Stack(
      fit: StackFit.expand,
      clipBehavior: Clip.none,
      children: [
        MediaQuery(
          key: _page,
          data: bar != null && beside
              ? around.copyWith(
                  padding: around.padding.copyWith(right: aside),
                  viewPadding: around.viewPadding.copyWith(right: aside),
                )
              : bar == null || widget.root
              ? around
              : keys > 0
              ? around.copyWith(
                  viewInsets: around.viewInsets.copyWith(bottom: taken),
                )
              : around.copyWith(
                  padding: around.padding.copyWith(bottom: taken),
                  viewPadding: around.viewPadding.copyWith(bottom: taken),
                ),
          child: _Room(this, widget.root ? taken : 0, child: widget.child),
        ),
        if (bar != null && beside)
          Positioned(
            bottom: floor,
            right: around.padding.right + edge,
            child: TextFieldTapRegion(
              child: Material(type: MaterialType.transparency, child: bar),
            ),
          )
        else if (bar != null)
          Positioned(
            bottom: floor,
            left: around.padding.left + edge,
            right: around.padding.right + edge,
            child: Center(
              heightFactor: 1,
              child: ConstrainedBox(
                constraints: BoxConstraints(
                  maxWidth: display.short
                      ? LandscapeDock.limit / 2
                      : PortraitDock.limit,
                ),
                child: TextFieldTapRegion(
                  child: Material(
                    type: MaterialType.transparency,
                    child: SizedBox(height: height, child: bar),
                  ),
                ),
              ),
            ),
          ),
      ],
    );
  }
}

class _Room extends InheritedWidget {
  const _Room(this.room, this.taken, {required super.child});
  final _SoundRoomState room;
  final double taken;

  @override
  bool updateShouldNotify(_Room old) => room != old.room || taken != old.taken;
}

class SoundControl extends StatefulWidget {
  const SoundControl({required this.child, super.key});
  final Widget child;

  @override
  State<SoundControl> createState() => _SoundControlState();
}

class _SoundControlState extends State<SoundControl> {
  _SoundRoomState? _room;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final room = context.getInheritedWidgetOfExactType<_Room>()?.room;
    if (room != _room) _room?.tell(this, shown: false);
    _room = room;
    room?.tell(this, shown: TickerMode.valuesOf(context).enabled);
  }

  @override
  void deactivate() {
    _room?.tell(this, shown: false);
    _room = null;
    super.deactivate();
  }

  @override
  void activate() {
    super.activate();
    didChangeDependencies();
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
