import 'package:flutter/material.dart';

import '../kit.dart';
import '../ui/scroll_edge.dart';
import 'artwork.dart';
import 'components.dart';
import 'destinations.dart';
import 'i18n/language.dart';
import 'landscape_dock.dart';
import 'library_session.dart';
import 'phone_bar.dart';
import 'phone_chrome.dart';
import 'portrait_dock.dart';

class WorkspaceFrame extends StatefulWidget {
  const WorkspaceFrame({
    super.key,
    required this.session,
    required this.safeBottom,
    required this.selected,
    required this.scrolled,
    required this.homeScroll,
    required this.expandedNote,
    required this.nav,
    required this.body,
    required this.account,
    required this.activity,
    required this.search,
    required this.back,
    required this.searching,
    required this.leaveSearch,
    required this.sidebar,
    required this.toggleSidebar,
    this.shortcut,
    this.player,
  });
  final LibrarySession session;
  final ScrollController homeScroll;
  final double safeBottom;
  final Destination selected;
  final bool scrolled, expandedNote, searching, sidebar;
  final Widget nav, body, account, activity;
  final Widget? shortcut;
  final Widget Function(double)? player;
  final VoidCallback search, back, leaveSearch, toggleSidebar;
  @override
  State<WorkspaceFrame> createState() => _Frame();
}

class _Frame extends State<WorkspaceFrame> {
  bool compact = false, hideAccount = false;
  double travel = 0;
  @override
  void didUpdateWidget(WorkspaceFrame old) {
    super.didUpdateWidget(old);
    if (widget.player == null) travel = 0;
    if (old.selected != widget.selected || old.searching != widget.searching) {
      if (widget.selected == Destination.home) {
        hideAccount =
            widget.homeScroll.hasClients && widget.homeScroll.offset > 26;
      }
      compact = false;
      travel = 0;
    }
  }

  bool onScroll(ScrollUpdateNotification event) {
    if (event.depth == 0 &&
        event.metrics.axis == Axis.vertical &&
        widget.selected == Destination.home) {
      final hide = event.metrics.extentBefore > 26;
      if (hide != hideAccount) setState(() => hideAccount = hide);
    }
    if (event.depth != 0 ||
        event.metrics.axis != Axis.vertical ||
        event.dragDetails == null ||
        event.metrics.outOfRange ||
        !displayOf(context).mobile ||
        MediaQuery.accessibleNavigationOf(context) ||
        MediaQuery.viewInsetsOf(context).bottom > 0) {
      return false;
    }
    if (widget.player == null) {
      compact = false;
      return false;
    }
    final delta = event.scrollDelta ?? 0;
    travel = (travel.sign == delta.sign ? travel : 0) + delta;
    if (!compact && travel >= 32 && event.metrics.extentBefore > 48) {
      setState(() => compact = true);
    } else if (compact && (travel <= -16 || event.metrics.extentBefore <= 4)) {
      setState(() => compact = false);
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final selected = widget.selected;
    final tv = d.couch;
    final keyboard = MediaQuery.viewInsetsOf(context).bottom > 0;
    final visible = !widget.expandedNote && !(keyboard && d.mobile);
    final playing = widget.player;
    final inset = d.short
        ? LandscapeDock.bottom
        : d.mobile
        ? 0.0
        : 10.0;
    final edge = d.short
        ? LandscapeDock.inset
        : d.mobile
        ? PortraitDock.edge(d.w)
        : 16.0;
    final browse =
        selected == Destination.home || selected == Destination.library;
    final underBar =
        d.mobile && visible && (browse || selected == Destination.notebook);
    final underlap = underBar ? widget.safeBottom : 0.0;
    final bottom = keyboard || !visible
        ? 0.0
        : d.mobile
        ? (d.short
              ? 70.0
              : playing != null || widget.shortcut != null
              ? 138.0
              : 84.0)
        : playing != null
        ? tv
              ? 124.0
              : 84.0
        : 0.0;
    final portrait = d.mobile && !d.short;
    final statusHeight = portrait
        ? MediaQuery.paddingOf(Navigator.of(context).context).top
        : 0.0;
    final actions = Row(
      mainAxisSize: MainAxisSize.min,
      spacing: tv ? 16 : 8,
      children: [widget.activity, widget.account],
    );
    final toggle = circle(
      context.words.settingsNavigation,
      Icons.view_sidebar_outlined,
      widget.toggleSidebar,
      flat: true,
    );
    final column = Column(
      children: [
        if (visible &&
            d.sidePanels &&
            widget.sidebar &&
            selected == Destination.home)
          SizedBox(
            height: 56,
            child: Padding(
              padding: const EdgeInsetsDirectional.only(start: 34),
              child: Row(
                children: [
                  Expanded(
                    child: text(
                      context.words.appTabHome,
                      32,
                      bold: true,
                      tracking: -.8,
                    ),
                  ),
                  widget.activity,
                ],
              ),
            ),
          ),
        if (!d.mobile && visible && !widget.sidebar)
          SizedBox(
            height: tv
                ? 80
                : d.browserTools
                ? d.browserBarHeight
                : d.tabletTools
                ? 56
                : 64,
            child: Padding(
              padding: EdgeInsets.symmetric(
                horizontal: tv
                    ? 50
                    : d.narrow
                    ? 16
                    : 24,
              ),
              child: d.narrow
                  ? NavigationToolbar(
                      middleSpacing: 8,
                      middle: widget.nav,
                      trailing: ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 144),
                        child: FittedBox(fit: BoxFit.scaleDown, child: actions),
                      ),
                    )
                  : Row(
                      children: [
                        SizedBox(width: tv ? 172 : 102),
                        Expanded(child: Align(child: widget.nav)),
                        SizedBox(
                          width: tv ? 172 : 102,
                          child: Align(
                            alignment: Alignment.centerRight,
                            child: FittedBox(
                              fit: BoxFit.scaleDown,
                              child: actions,
                            ),
                          ),
                        ),
                      ],
                    ),
            ),
          ),
        Expanded(
          child: Stack(
            fit: StackFit.expand,
            clipBehavior: Clip.none,
            children: [
              Positioned.fill(
                bottom: !tv && (browse || underBar) ? -underlap : bottom,
                child: NotificationListener<ScrollUpdateNotification>(
                  onNotification: onScroll,
                  child: PhoneChrome(
                    button: d.mobile ? widget.account : null,
                    clearance: underBar ? bottom + underlap : 0,
                    backgroundInsets: portrait && selected == Destination.ask
                        ? EdgeInsets.only(
                            top: statusHeight,
                            bottom: bottom + widget.safeBottom,
                          )
                        : EdgeInsets.zero,
                    child: widget.body,
                  ),
                ),
              ),
              if (portrait && browse && visible && !keyboard)
                Positioned(
                  bottom: -underlap,
                  left: 0,
                  right: 0,
                  height: underlap + 40,
                  child: const ScrollEdge(
                    top: false,
                    shade: .07,
                    strength: .34,
                  ),
                ),
              if (portrait && selected == Destination.home)
                StatusEdge(widget.homeScroll),
              if (d.mobile && selected == Destination.home)
                Positioned(
                  top: 8,
                  right: 18,
                  child: IgnorePointer(
                    ignoring: widget.scrolled || hideAccount,
                    child: ExcludeFocus(
                      excluding: widget.scrolled || hideAccount,
                      child: AnimatedOpacity(
                        duration: motion(context, 140),
                        opacity: widget.scrolled || hideAccount ? 0 : 1,
                        child: actions,
                      ),
                    ),
                  ),
                ),
              if (visible && !keyboard && (d.mobile || playing != null))
                Positioned(
                  key: const ValueKey('workspace-dock'),
                  bottom: inset,
                  left: edge,
                  right: edge,
                  child: Center(
                    child: ConstrainedBox(
                      constraints: BoxConstraints(
                        maxWidth: d.short
                            ? LandscapeDock.limit
                            : d.mobile
                            ? 440
                            : tv
                            ? 950
                            : 690,
                      ),
                      child: d.mobile
                          ? PhoneBar(
                              nav: widget.nav,
                              dest: selected,
                              compact: compact && browse,
                              restore: () => setState(() {
                                travel = 0;
                                compact = false;
                              }),
                              searching: widget.searching,
                              search: widget.search,
                              back: widget.leaveSearch,
                              player: playing,
                              shortcut: widget.shortcut,
                            )
                          : playing!(0),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ],
    );
    return PopScope(
      canPop: selected == Destination.home && !widget.sidebar,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) {
          if (widget.sidebar) {
            widget.toggleSidebar();
          } else {
            widget.back();
          }
        }
      },
      child: Stack(
        clipBehavior: Clip.none,
        fit: StackFit.expand,
        children: [
          Positioned(
            left: -110,
            right: -110,
            top: -68,
            bottom: tv ? -68 : -50,
            child: IgnorePointer(
              child: _WorkspaceLight(
                widget.session,
                selected,
                widget.homeScroll,
              ),
            ),
          ),
          Row(
            children: [
              if (d.sidePanels)
                AnimatedSwitcher(
                  duration: motion(context, 335),
                  switchInCurve: curve,
                  switchOutCurve: curve.flipped,
                  transitionBuilder: (panel, animation) => AnimatedBuilder(
                    animation: animation,
                    child: panel,
                    builder: (c, child) => Align(
                      widthFactor: animation.value,
                      alignment: AlignmentDirectional.centerEnd,
                      child: child,
                    ),
                  ),
                  child: widget.sidebar && visible ? widget.nav : null,
                )
              else if (widget.sidebar && visible)
                Padding(
                  padding: const EdgeInsets.fromLTRB(14, 14, 8, 14),
                  child: SizedBox(
                    width: 212,
                    child: GlassSurface(
                      radius: 28,
                      child: Padding(
                        padding: const EdgeInsets.all(12),
                        child: Column(
                          children: [
                            Align(
                              alignment: Alignment.centerLeft,
                              child: toggle,
                            ),
                            gap(18),
                            Expanded(
                              child: SingleChildScrollView(child: widget.nav),
                            ),
                            actions,
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              Expanded(child: column),
            ],
          ),
        ],
      ),
    );
  }
}

class _WorkspaceLight extends StatelessWidget {
  const _WorkspaceLight(this.session, this.selected, this.scroll);
  final LibrarySession session;
  final Destination selected;
  final ScrollController scroll;

  @override
  Widget build(BuildContext context) {
    final home = selected == Destination.home;
    final display = displayOf(context);
    final light = ListenableBuilder(
      listenable: session,
      builder: (_, _) => FutureBuilder(
        future: session.home,
        builder: (_, snapshot) => BookLight(
          session,
          home ? snapshot.data?.featured : null,
          const SizedBox.expand(),
          navigation: display.mobile,
          dim: home
              ? .025
              : selected == Destination.ask
              ? .55
              : .78,
        ),
      ),
    );
    if (!home || !display.readerChrome) return light;
    return ColoredBox(
      color: display.mobile
          ? Tones.of(context).navigationCanvas
          : Tones.of(context).canvas,
      child: ListenableBuilder(
        listenable: scroll,
        child: light,
        builder: (_, child) => Transform.translate(
          offset: Offset(
            0,
            scroll.hasClients && scroll.position.hasContentDimensions
                ? -scroll.position.extentBefore.clamp(0.0, display.h)
                : 0,
          ),
          child: child,
        ),
      ),
    );
  }
}
