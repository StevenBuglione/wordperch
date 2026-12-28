import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/scroll_value.dart';
import 'artwork.dart';
import 'components.dart';
import 'destinations.dart';
import 'dock_scroll.dart';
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
    required this.search,
    required this.back,
    required this.searching,
    required this.leaveSearch,
    this.player,
    this.aside,
    this.chatBar,
  });
  final LibrarySession session;
  final ScrollController homeScroll;
  final double safeBottom;
  final Destination selected;
  final bool expandedNote, searching;
  final Widget nav, body, account;
  final Widget Function(double)? player;
  final PlayerAside? aside;
  final Widget Function(Widget? Function(ValueNotifier<double> fold) dock)?
  chatBar;
  final VoidCallback search, back, leaveSearch;
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final keyboard = MediaQuery.viewInsetsOf(context).bottom > 0;
    final visible = !expandedNote && !keyboard;
    final playing = player;
    final inset = d.short ? LandscapeDock.bottom : 0.0;
    final edge = d.short ? LandscapeDock.inset : PortraitDock.edge(d.w);
    final browse =
        selected == Destination.home || selected == Destination.library;
    final underBar =
        visible &&
        (browse ||
            selected == Destination.notebook ||
            selected == Destination.authors ||
            selected == Destination.series ||
            chatBar != null && selected == Destination.ask);
    final alone = expandedNote && !keyboard;
    final underlap = underBar || alone ? safeBottom : 0.0;
    final bottom = keyboard || !visible
        ? 0.0
        : d.short
        ? 70.0
        : playing != null
        ? 138.0
        : 84.0;
    final portrait = !d.short;
    final around = MediaQuery.of(context);
    final screen = MediaQuery.paddingOf(Navigator.of(context).context);
    final statusHeight = portrait ? screen.top : 0.0;
    final sides = d.short
        ? EdgeInsets.only(left: screen.left, right: screen.right)
        : EdgeInsets.zero;
    final actions = Padding(
      padding: const EdgeInsetsDirectional.only(start: 8),
      child: account,
    );
    final column = Column(
      children: [
        Expanded(
          child: Stack(
            fit: StackFit.expand,
            clipBehavior: Clip.none,
            children: [
              Positioned.fill(
                bottom: browse || underBar || alone ? -underlap : bottom,
                child: DockScroll.content(
                  PhoneChrome(
                    button: account,
                    homeActions: actions,
                    clearance:
                        (underBar || alone ? bottom + underlap : 0) +
                        SoundRoom.takenOf(context),
                    status: statusHeight,
                    backgroundInsets: selected == Destination.ask
                        ? sides.copyWith(
                            top: statusHeight,
                            bottom: chatBar == null
                                ? bottom + safeBottom
                                : visible
                                ? 0
                                : safeBottom,
                          )
                        : selected == Destination.notebook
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
              else if (visible && !keyboard)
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
                            : PortraitDock.limit,
                      ),
                      child: FocusTraversalGroup(
                        child: ScrollingPhoneBar(
                          nav: nav,
                          dest: selected,
                          searching: searching,
                          search: search,
                          back: leaveSearch,
                          player: playing,
                          aside: aside,
                        ),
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
      canPop: selected == Destination.home,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) back();
      },
      child: Stack(
        clipBehavior: Clip.none,
        fit: StackFit.expand,
        children: [
          Positioned(
            left: -110,
            right: -110,
            top: -68,
            bottom: -50,
            child: IgnorePointer(
              child: WorkspaceLight(session, selected, homeScroll),
            ),
          ),
          DockScroll(child: column),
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
          navigation: true,
          dim: home
              ? .025
              : selected == Destination.ask
              ? .55
              : .78,
        ),
      ),
    );
    if (!home) return light;
    return ColoredBox(
      color: Tones.of(context).navigationCanvas,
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
