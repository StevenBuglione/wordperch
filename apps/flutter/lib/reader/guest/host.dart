import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../library_session.dart';
import 'guest.dart';
import 'stage.dart';

class GuestHost {
  GuestHost(this.session, this.guest, this._navigator) {
    guest.addListener(_look);
  }
  final LibrarySession session;
  final TvGuest guest;
  final NavigatorState? Function() _navigator;
  Route<void>? _route;

  void _look() {
    if (guest.open == (_route != null)) return;
    guest.open ? _show() : _hide();
  }

  void _show() {
    final navigator = _navigator();
    if (navigator == null) return;
    final route = _route = PageRouteBuilder<void>(
      transitionDuration: motion(navigator.context, 320),
      reverseTransitionDuration: motion(navigator.context, 240),
      pageBuilder: (_, _, _) => GuestStage(session, guest),
      transitionsBuilder: (_, shown, _, child) =>
          FadeTransition(opacity: shown, child: child),
    );
    unawaited(
      navigator.push(route).whenComplete(() {
        if (_route != route) return;
        _route = null;
        guest.leave();
      }),
    );
  }

  void _hide() {
    final route = _route;
    _route = null;
    if (route == null || !route.isActive) return;
    final navigator = route.navigator!;
    route.isCurrent ? navigator.pop() : navigator.removeRoute(route);
  }

  void dispose() => guest.removeListener(_look);
}
