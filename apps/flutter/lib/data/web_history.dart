import 'dart:async';
import 'dart:js_interop';
import 'dart:ui_web' as ui_web;

import 'package:web/web.dart' as web;

import 'location.dart';

extension type _Step(web.PopStateEvent event) implements web.PopStateEvent {
  @JS('hasUAVisualTransition')
  external JSBoolean? get _shown;
  bool get shown => _shown?.toDart ?? false;
}

class WebHistory implements BrowserHistory {
  WebHistory() {
    ui_web.urlStrategy = null;
  }
  StreamSubscription<web.PopStateEvent>? _changes;
  @override
  void listen(HistoryEvent? change) {
    unawaited(_changes?.cancel());
    _changes = change == null
        ? null
        : web.window.onPopState.listen((event) {
            final target = event.state.dartify();
            change(
              target is num &&
                      target.isFinite &&
                      target > 0 &&
                      target == target.truncate()
                  ? target.toInt()
                  : null,
              ReaderLocation.parse(web.window.location.hash),
              shown: _Step(event).shown,
            );
          });
  }

  void _title(ReaderLocation location) {
    web.document.title = location.title.isEmpty
        ? 'WordPerch'
        : '${location.title} · WordPerch';
  }

  @override
  void replace(int depth, ReaderLocation location) {
    _title(location);
    web.window.history.replaceState(depth.toJS, '', location.hash);
  }

  @override
  void push(int depth, ReaderLocation location) {
    _title(location);
    web.window.history.pushState(depth.toJS, '', location.hash);
  }

  @override
  void go(int steps) => web.window.history.go(steps);
}
