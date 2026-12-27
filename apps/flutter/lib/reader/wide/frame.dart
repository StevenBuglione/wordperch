import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/focus_reach.dart';
import '../../ui/spoken_turn.dart';
import '../../ui/top_middle.dart';
import '../dock_scroll.dart';
import '../library_session.dart';
import '../phone_chrome.dart';
import '../portrait_dock.dart';
import '../primary_bar.dart';
import '../step_aside.dart';
import 'beside.dart';
import 'keys.dart';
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
    this.over,
    this.field,
    this.headed = false,
    this.heldWidth,
    this.seat,
    this.composer,
    this.escape,
    super.key,
  });
  final PrimaryBar nav;
  final LibrarySession session;
  final Widget light, child;
  final Widget? leading, trailing, account, held, over, composer;
  final ValueListenable<double>? field;
  final bool headed;
  final double Function(double width)? heldWidth;
  final HeldSeat? seat;
  final VoidCallback? escape;

  static const _bar = 48.0, _drop = 6.0;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: wideMenu,
    builder: (context, _) => WideKeys(
      wideKeys(
        context,
        nav,
        foldable: WideRoom(MediaQuery.sizeOf(context).width).besides,
      ),
      back: escape ?? () => unawaited(Navigator.maybePop(context)),
      child: FocusTraversalGroup(
        policy: OrderedTraversalPolicy(),
        child: _frame(context),
      ),
    ),
  );

  static Widget _turn(double place, Widget child) => FocusTraversalOrder(
    order: NumericFocusOrder(place),
    child: SpokenTurn(place, child: FocusTraversalGroup(child: child)),
  );

  static double _rest(double floor, double bare, [double above = 2]) =>
      floor > 0 ? floor + above : bare;

  Widget _seat(bool hidden, Widget bar, WideRoom room, double slot) => HeldOut(
    hidden ? 0 : 1,
    child: Center(
      heightFactor: 1,
      child: ConstrainedBox(
        constraints: BoxConstraints(
          maxWidth: math.min(_most(room), slot - 2 * WideRoom.side(slot)),
        ),
        child: _turn(4.5, bar),
      ),
    ),
  );

  static double _most(WideRoom room) => room.besides ? 480 : 440;

  Widget _frame(BuildContext context) {
    final around = MediaQuery.of(context);
    final room = WideRoom(around.size.width);
    final open = menuOpen(context);
    final menu = WideRoom.menuWidth(context);
    final start = open ? menu + WideRoom.inset : 0.0;
    final width = around.size.width - start;
    final tabs = WideTabs.measure(context, nav, foldable: room.besides);
    final drop = !open && tabs.crowded ? WideTabs.height + 8 : 0.0;
    final held = composer == null ? this.held : null;
    final seat = this.seat?.call(width, around.textScaler.scale(17) / 17);
    final slot = seat?.width ?? width;
    final parted = !open && drop == 0 && (seat?.start ?? 0) > 0;
    final pane = parted ? ListBeside.under : drop;
    final widest = switch (heldWidth) {
      final most? => math.min(most(slot), slot - 2 * WideRoom.side(slot)),
      null => _most(room),
    };
    final apart = (around.size.width - tabs.bar) / 2 - WideRoom.side(width);
    final badge = drop > 0 && apart >= _bar + 10 ? account : null;
    final placed = open || badge != null;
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
          final floor = clock > 0 ? PortraitDock.floor(screen.bottom) : 0.0;
          final typing = around.viewInsets.bottom > 0;
          final foot = typing ? 6.0 : _rest(floor, 18) - below;
          final edge = WideRoom.side(width);
          final lift = over == null ? 0.0 : _bar + PortraitDock.gap;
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
                top: first + drop,
                bottom: -below,
                child: MediaQuery(
                  data: around.copyWith(
                    size: Size(width, around.size.height),
                    padding: EdgeInsets.zero,
                    viewInsets: typing && held != null
                        ? around.viewInsets.copyWith(
                            bottom:
                                around.viewInsets.bottom + foot + _bar + lift,
                          )
                        : around.viewInsets,
                  ),
                  child: _turn(
                    4,
                    DockScroll(
                      child: DockScroll.content(
                        PhoneChrome(
                          button: placed ? null : account,
                          homeActions: placed ? null : account,
                          clearance:
                              below +
                              foot +
                              (held == null ? 0 : _bar + 14 + lift),
                          status: clock + pad + drop,
                          backgroundInsets: EdgeInsetsDirectional.only(
                            start: start,
                            top: above + first + drop,
                          ).resolve(Directionality.of(context)),
                          child: FocusReach(
                            above: _bar + 16,
                            below:
                                below +
                                foot +
                                (held == null ? 8 : _bar + 22 + lift),
                            child: TopMiddle(
                              open || drop > 0 ? 0 : tabs.bar,
                              child: child,
                            ),
                          ),
                        ),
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
                          width: menu,
                          top: clock > 0 ? first : WideRoom.inset,
                          bottom: _rest(floor, WideRoom.inset, 0) - below,
                          child: _turn(
                            2,
                            WideMenu(
                              nav,
                              name: session.reader.name,
                              unread: session.attention,
                            ),
                          ),
                        )
                      else
                        Positioned(
                          top: first + _drop,
                          left: drop > 0 ? edge : 120,
                          right: drop > 0 ? edge : 120,
                          child: Center(
                            child: _turn(
                              2,
                              WideTabs(nav, foldable: room.besides),
                            ),
                          ),
                        ),
                      if (badge case final mine?)
                        PositionedDirectional(
                          end: edge,
                          top: first + _drop,
                          child: _turn(3, mine),
                        ),
                      if (leading case final tool?)
                        PositionedDirectional(
                          start: start + edge,
                          top: first + _drop + drop,
                          child: _turn(open ? 2.5 : 1, tool),
                        ),
                      if (trailing case final tool?)
                        PositionedDirectional(
                          end: edge,
                          top: first + _drop + drop,
                          child: _turn(3, tool),
                        ),
                      if (over case final bar? when composer != null)
                        AnimatedBuilder(
                          animation: field ?? kAlwaysDismissedAnimation,
                          child: SpokenTurn(
                            4.5,
                            child: _seat(typing, bar, room, slot),
                          ),
                          builder: (context, bar) => PositionedDirectional(
                            start: start + (seat?.start ?? 0),
                            width: slot,
                            bottom:
                                foot + (field?.value ?? 0) + PortraitDock.gap,
                            child: bar!,
                          ),
                        ),
                      if (composer case final field?)
                        PositionedDirectional(
                          start: start + (seat?.start ?? 0),
                          width: slot,
                          top: over == null && !headed ? first : first + pane,
                          bottom: foot,
                          child: MediaQuery(
                            data: around.copyWith(
                              size: Size(slot, around.size.height),
                            ),
                            child: _turn(5, field),
                          ),
                        ),
                      if (held case final bar?)
                        PositionedDirectional(
                          start: start + (seat?.start ?? 0),
                          width: slot,
                          bottom: foot,
                          child: Column(
                            mainAxisSize: MainAxisSize.min,
                            spacing: PortraitDock.gap,
                            children: [
                              if (over case final film?)
                                SpokenTurn(
                                  4.5,
                                  child: _seat(false, film, room, slot),
                                ),
                              Center(
                                heightFactor: 1,
                                child: ConstrainedBox(
                                  constraints: BoxConstraints(maxWidth: widest),
                                  child: _turn(5, bar),
                                ),
                              ),
                            ],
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
