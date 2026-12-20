import 'package:flutter/material.dart';
import '../kit.dart';
import '../ui/navigation_mark.dart';
import 'components.dart';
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
    final w = context.words;
    final mini = player;
    Widget endpoint(
      String name,
      IconData icon,
      VoidCallback run, {
      required bool selected,
    }) => GlassSurface(
      overArtwork: true,
      child: Press(
        name,
        run,
        SizedBox.square(
          dimension: PortraitDock.height,
          child: ColoredBox(
            color:
                selected &&
                    Tones.of(context) == Tones.phoneDark &&
                    !AccessScope.opaque(context)
                ? const Color(0x48000000)
                : Colors.transparent,
            child: Center(
              child: NavigationMark(
                icon,
                selected
                    ? GlassSurface.selection(context)
                    : Tones.of(context).ink,
                25,
              ),
            ),
          ),
        ),
      ),
    );
    if (d.short) {
      return LandscapeBar(nav, mini?.call(0));
    }
    if (mini == null) {
      return Column(mainAxisSize: MainAxisSize.min, children: [?shortcut, nav]);
    }
    return LayoutBuilder(
      builder: (context, bounds) => TweenAnimationBuilder<double>(
        tween: Tween(end: compact ? 1 : 0),
        duration: motion(context, PortraitDock.duration),
        curve: Curves.easeOutCubic,
        builder: (context, t, _) {
          final inset = PortraitDock.playerInset(bounds.maxWidth) * t;
          final showTabs = (1 - t / .55).clamp(0.0, 1.0);
          final alpha = ((t - .4) / .50).clamp(0.0, 1.0);
          return SizedBox(
            height: PortraitDock.expanded,
            child: Stack(
              clipBehavior: Clip.none,
              children: [
                if (showTabs > 0)
                  Positioned(
                    left: 0,
                    right: 0,
                    bottom: 0,
                    child: _DockLayer(
                      active: !compact,
                      opacity: showTabs,
                      child: Transform.scale(
                        scale: .75 + .25 * showTabs,
                        alignment: AlignmentDirectional.centerStart,
                        transformHitTests: false,
                        child: nav,
                      ),
                    ),
                  ),
                if (alpha > 0)
                  Positioned(
                    bottom: PortraitDock.inset,
                    left: PortraitDock.inset,
                    right: PortraitDock.inset,
                    child: _DockLayer(
                      active: compact,
                      opacity: alpha,
                      child: Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          Transform.scale(
                            scale: .88 + .12 * alpha,
                            child: searching
                                ? endpoint(
                                    w.commonBack,
                                    Icons.arrow_back_ios_new,
                                    back,
                                    selected: false,
                                  )
                                : endpoint(
                                    w.settingsNavigation,
                                    dest.icon,
                                    restore,
                                    selected: true,
                                  ),
                          ),
                          Transform.scale(
                            scale: .88 + .12 * alpha,
                            child: endpoint(w.appTabSearch, Icons.search, () {
                              restore();
                              search();
                            }, selected: searching),
                          ),
                        ],
                      ),
                    ),
                  ),
                Positioned(
                  bottom:
                      PortraitDock.lift +
                      (PortraitDock.inset - PortraitDock.lift) * t,
                  left: inset,
                  right: inset,
                  child: mini(t),
                ),
              ],
            ),
          );
        },
      ),
    );
  }
}

class _DockLayer extends StatelessWidget {
  const _DockLayer({
    required this.active,
    required this.opacity,
    required this.child,
  });

  final bool active;
  final double opacity;
  final Widget child;

  @override
  Widget build(BuildContext context) => ExcludeFocus(
    excluding: !active,
    child: ExcludeSemantics(
      excluding: !active,
      child: IgnorePointer(
        ignoring: !active,
        child: Opacity(opacity: opacity, child: child),
      ),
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

class PhoneBarFade extends StatelessWidget {
  const PhoneBarFade({
    this.backdrop,
    this.overText = false,
    this.overCovers = false,
    super.key,
  });
  final bool overText, overCovers;
  final Color? backdrop;

  @override
  Widget build(BuildContext context) {
    final canvas = backdrop ?? Tones.of(context).canvas;
    final covers =
        overCovers &&
        !AccessScope.opaque(context) &&
        Tones.of(context) == Tones.phoneDark;
    return IgnorePointer(
      child: DecoratedBox(
        decoration: BoxDecoration(
          gradient: LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [
              canvas.withValues(alpha: 0),
              if (overText) canvas.withValues(alpha: .82),
              canvas.withValues(
                alpha: overText
                    ? .98
                    : covers
                    ? .56
                    : .86,
              ),
            ],
            stops: overText
                ? const [0, .29, 1]
                : covers
                ? const [.52, 1]
                : const [.38, 1],
          ),
        ),
      ),
    );
  }
}
