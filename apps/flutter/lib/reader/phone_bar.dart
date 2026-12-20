import 'package:flutter/material.dart';
import '../ui/adaptive.dart';
import '../ui/phone_tab_fold.dart';
import 'destinations.dart';
import 'i18n/language.dart';
import 'landscape_dock.dart';
import 'portrait_dock.dart';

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
    this.shortcut,
  });
  final Widget nav;
  final Widget? shortcut;
  final Widget Function(double)? player;
  final Destination dest;
  final bool compact, searching;
  final VoidCallback restore, search, back;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final mini = player;
    if (d.short) {
      return LandscapeBar(nav, mini?.call(0));
    }
    if (mini == null) {
      return Column(mainAxisSize: MainAxisSize.min, children: [?shortcut, nav]);
    }
    final w = context.words;
    return _ListeningBar(
      compact: compact,
      player: mini,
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
  });

  final bool compact;
  final Widget Function(double) player;
  final Widget nav;
  final DockButton start, end;

  @override
  State<_ListeningBar> createState() => _ListeningBarState();
}

class _ListeningBarState extends State<_ListeningBar>
    with SingleTickerProviderStateMixin {
  late final _position = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: PortraitDock.duration),
    value: widget.compact ? 1 : 0,
  );
  bool _reduced = false;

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
    if (_reduced) {
      _position.value = widget.compact ? 1 : 0;
    } else if (widget.compact) {
      _position.forward();
    } else {
      _position.reverse();
    }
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
        final t = _position.value;
        final shrink = PortraitDock.narrow.transform(t);
        final drop = PortraitDock.descend.transform(t);
        final inset = PortraitDock.playerInset(bounds.maxWidth) * shrink;
        return SizedBox(
          height: PortraitDock.expanded,
          child: Stack(
            clipBehavior: Clip.none,
            children: [
              Positioned(
                left: 0,
                right: 0,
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
              Positioned(
                bottom:
                    PortraitDock.lift +
                    (PortraitDock.inset - PortraitDock.lift) * drop,
                left: inset,
                right: inset,
                child: widget.player(shrink),
              ),
            ],
          ),
        );
      },
    ),
  );
}

class LandscapeBar extends StatelessWidget {
  const LandscapeBar(this.nav, this.mini, {super.key});
  final Widget nav;
  final Widget? mini;
  @override
  Widget build(BuildContext context) {
    final mini = this.mini;
    if (mini == null) {
      return Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 614),
          child: nav,
        ),
      );
    }
    return LayoutBuilder(
      builder: (context, box) {
        final width = LandscapeDock.width(box.maxWidth);
        final dock = LandscapeDock.player(width);
        return Row(
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: LandscapeDock.gap,
          children: [
            SizedBox(
              width: (width - dock - LandscapeDock.gap).clamp(0.0, width),
              child: nav,
            ),
            SizedBox(width: dock, child: mini),
          ],
        );
      },
    );
  }
}
