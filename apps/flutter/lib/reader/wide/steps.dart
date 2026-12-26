import 'package:flutter/widgets.dart';

import '../navigation.dart';

class PageSteps extends NavigatorObserver {
  PageSteps(this._moved);
  final VoidCallback _moved;
  final open = <Route<dynamic>>[];
  ReaderNavigation? outer;
  Route<dynamic>? quiet;

  static const base = ReaderLocation(['settings'], 'Settings');

  static ReaderLocation? _place(Route<dynamic> route) =>
      switch (route.settings.arguments) {
        final ReaderLocation place => place,
        _ => null,
      };

  @override
  void didPush(Route<dynamic> route, Route<dynamic>? previousRoute) {
    if (previousRoute == null) return;
    open.add(route);
    if (_place(route) case final place?) {
      route == quiet ? outer?.current(place) : outer?.step(route, place);
    }
    _moved();
  }

  @override
  void didPop(Route<dynamic> route, Route<dynamic>? previousRoute) {
    if (!open.remove(route)) return;
    if (route == quiet) {
      quiet = null;
      outer?.current(base);
    } else {
      outer?.unstep([route]);
    }
    _moved();
  }

  @override
  void didRemove(Route<dynamic> route, Route<dynamic>? previousRoute) =>
      didPop(route, previousRoute);

  void close() {
    outer?.unstep(open);
    outer = null;
  }
}
