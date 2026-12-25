import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../dock_scroll.dart';
import '../library_session.dart';
import '../phone_chrome.dart';
import '../primary_bar.dart';
import 'room.dart';
import 'tabs.dart';

class WideFrame extends StatelessWidget {
  const WideFrame({
    required this.nav,
    required this.session,
    required this.light,
    required this.child,
    this.leading,
    this.trailing,
    this.account,
    this.held,
    super.key,
  });
  final PrimaryBar nav;
  final LibrarySession session;
  final Widget light, child;
  final Widget? leading, trailing, account, held;

  static const _bar = 48.0;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: wideMenu,
    builder: (context, _) => _frame(context),
  );

  Widget _frame(BuildContext context) {
    final around = MediaQuery.of(context);
    final room = WideRoom(around.size.width);
    final open = menuOpen(context);
    final start = open ? WideRoom.menu + WideRoom.inset : 0.0;
    final width = around.size.width - start;
    return Material(
      type: MaterialType.transparency,
      child: LayoutBuilder(
        builder: (context, box) {
          final screen = MediaQuery.paddingOf(Navigator.of(context).context);
          final whole = box.maxHeight >= around.size.height;
          final clock = screen.top;
          final above = whole ? 0.0 : clock;
          final below = whole
              ? 0.0
              : math.max(0.0, around.size.height - box.maxHeight - clock);
          final pad = clock > 0 ? 0.0 : 14.0;
          final first = (whole ? clock : 0.0) + pad;
          final foot = clock > 0 ? (whole ? screen.bottom : 0.0) + 2 : 18.0;
          final edge = WideRoom.side(width);
          return Stack(
            fit: StackFit.expand,
            clipBehavior: Clip.none,
            children: [
              Positioned(
                left: 0,
                right: 0,
                top: -above,
                bottom: -below,
                child: IgnorePointer(child: light),
              ),
              PositionedDirectional(
                start: start,
                width: width,
                top: first,
                bottom: -below,
                child: MediaQuery(
                  data: around.copyWith(
                    size: Size(width, around.size.height),
                    padding: EdgeInsets.zero,
                  ),
                  child: DockScroll(
                    child: DockScroll.content(
                      PhoneChrome(
                        button: open ? null : account,
                        homeActions: open ? null : account,
                        clearance:
                            below + foot + (held == null ? 0 : _bar + 14),
                        status: clock + pad,
                        child: child,
                      ),
                    ),
                  ),
                ),
              ),
              Positioned.fill(
                child: GlassGroup(
                  child: Stack(
                    fit: StackFit.expand,
                    clipBehavior: Clip.none,
                    children: [
                      if (open)
                        PositionedDirectional(
                          start: WideRoom.inset,
                          width: WideRoom.menu,
                          top: clock > 0 ? first : WideRoom.inset,
                          bottom: clock > 0 ? foot - 2 : WideRoom.inset,
                          child: WideMenu(nav, name: session.reader.name),
                        )
                      else
                        Positioned(
                          top: first + 4,
                          left: 120,
                          right: 120,
                          child: Center(
                            child: WideTabs(nav, foldable: room.besides),
                          ),
                        ),
                      if (leading case final tool?)
                        PositionedDirectional(
                          start: start + edge,
                          top: first + 5,
                          child: tool,
                        ),
                      if (trailing case final tool?)
                        PositionedDirectional(
                          end: edge,
                          top: first + 5,
                          child: tool,
                        ),
                      if (held case final bar?)
                        PositionedDirectional(
                          start: start,
                          width: width,
                          bottom: foot,
                          child: Center(
                            child: ConstrainedBox(
                              constraints: BoxConstraints(
                                maxWidth: room.besides ? 480 : 440,
                              ),
                              child: bar,
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
              ),
            ],
          );
        },
      ),
    );
  }
}
