import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/scroll_value.dart';
import 'artwork.dart';
import 'components.dart';
import 'destinations.dart';
import 'dock_scroll.dart';
import 'i18n/language.dart';
import 'landscape_dock.dart';
import 'library_session.dart';
import 'phone_bar.dart';
import 'phone_chrome.dart';
import 'portrait_dock.dart';
import 'sound_room.dart';
import 'step_aside.dart';

class WorkspaceFrame extends StatelessWidget {
  const WorkspaceFrame({
    super.key,
    required this.session,
    required this.safeBottom,
    required this.selected,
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
    this.player,
    this.aside,
    this.chatBar,
  });
  final LibrarySession session;
  final ScrollController homeScroll;
  final double safeBottom;
  final Destination selected;
  final bool expandedNote, searching, sidebar;
  final Widget nav, body, account, activity;
  final Widget Function(double)? player;
  final PlayerAside? aside;
  final Widget Function(Widget? Function(ValueNotifier<double> fold) dock)?
  chatBar;
  final VoidCallback search, back, leaveSearch, toggleSidebar;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tv = d.couch;
    final keyboard = MediaQuery.viewInsetsOf(context).bottom > 0;
    final visible = !expandedNote && !(keyboard && d.mobile);
    final playing = player;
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
        d.mobile &&
        visible &&
        (browse ||
            selected == Destination.notebook ||
            selected == Destination.authors ||
            selected == Destination.series ||
            chatBar != null && selected == Destination.ask);
    final alone = d.mobile && expandedNote && !keyboard;
    final underlap = underBar || alone ? safeBottom : 0.0;
    final bottom = keyboard || !visible
        ? 0.0
        : d.mobile
        ? (d.short
              ? 70.0
              : playing != null
              ? 138.0
              : 84.0)
        : playing != null
        ? tv
              ? 124.0
              : 84.0
        : 0.0;
    final portrait = d.mobile && !d.short;
    final around = MediaQuery.of(context);
    final screen = MediaQuery.paddingOf(Navigator.of(context).context);
    final statusHeight = portrait ? screen.top : 0.0;
    final sides = d.short
        ? EdgeInsets.only(left: screen.left, right: screen.right)
        : EdgeInsets.zero;
    final actions = Row(
      mainAxisSize: MainAxisSize.min,
      spacing: tv ? 16 : 8,
      children: [activity, account],
    );
    final toggle = circle(
      context.words.settingsNavigation,
      Icons.view_sidebar_outlined,
      toggleSidebar,
      flat: true,
    );
    final column = Column(
      children: [
        if (visible && d.sidePanels && sidebar && selected == Destination.home)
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
                      phone: PhoneText.title,
                    ),
                  ),
                  activity,
                ],
              ),
            ),
          ),
        if (!d.mobile && visible && !sidebar)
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
                      middle: nav,
                      trailing: ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 144),
                        child: FittedBox(fit: BoxFit.scaleDown, child: actions),
                      ),
                    )
                  : Row(
                      children: [
                        SizedBox(width: tv ? 172 : 102),
                        Expanded(child: Align(child: nav)),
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
                bottom: !tv && (browse || underBar || alone)
                    ? -underlap
                    : bottom,
                child: DockScroll.content(
                  PhoneChrome(
                    button: d.mobile ? account : null,
                    homeActions: d.mobile ? actions : null,
                    clearance:
                        (underBar || alone ? bottom + underlap : 0) +
                        SoundRoom.takenOf(context),
                    status: statusHeight,
                    backgroundInsets: d.mobile && selected == Destination.ask
                        ? sides.copyWith(
                            top: statusHeight,
                            bottom: chatBar == null
                                ? bottom + safeBottom
                                : visible
                                ? 0
                                : safeBottom,
                          )
                        : d.mobile && selected == Destination.notebook
                        ? sides.copyWith(top: screen.top)
                        : EdgeInsets.zero,
                    child: MediaQuery(
                      data: around.copyWith(
                        size: Size(
                          around.size.width - sides.horizontal,
                          around.size.height,
                        ),
                      ),
                      child: FocusTraversalGroup(child: body),
                    ),
                  ),
                ),
              ),
              if (chatBar case final bar?)
                Positioned.fill(
                  child: bar(
                    (fold) =>
                        expandedNote || keyboard && selected != Destination.ask
                        ? null
                        : ScrollingPhoneBar(
                            nav: nav,
                            dest: selected,
                            searching: searching,
                            search: search,
                            back: leaveSearch,
                            player: playing,
                            fold: fold,
                            aside: aside,
                          ),
                  ),
                )
              else if (visible && !keyboard && (d.mobile || playing != null))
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
                            ? PortraitDock.limit
                            : tv
                            ? 950
                            : 690,
                      ),
                      child: FocusTraversalGroup(
                        child: d.mobile
                            ? ScrollingPhoneBar(
                                nav: nav,
                                dest: selected,
                                searching: searching,
                                search: search,
                                back: leaveSearch,
                                player: playing,
                                aside: aside,
                              )
                            : playing!(0),
                      ),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ],
    );
    return PopScope(
      canPop: selected == Destination.home && !sidebar,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) {
          if (sidebar) {
            toggleSidebar();
          } else {
            back();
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
              child: WorkspaceLight(session, selected, homeScroll),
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
                  child: sidebar && visible ? nav : null,
                )
              else if (sidebar && visible)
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
                            Expanded(child: SingleChildScrollView(child: nav)),
                            actions,
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              Expanded(child: DockScroll(child: column)),
            ],
          ),
        ],
      ),
    );
  }
}

class WorkspaceLight extends StatelessWidget {
  const WorkspaceLight(this.session, this.selected, this.scroll, {super.key});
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
      child: ScrollValue<double>(
        source: scroll,
        read: () =>
            scroll.positions.length == 1 && scroll.position.hasContentDimensions
            ? -scroll.position.extentBefore.clamp(0.0, display.h)
            : 0,
        child: light,
        builder: (_, dy, child) =>
            Transform.translate(offset: Offset(0, dy), child: child),
      ),
    );
  }
}
