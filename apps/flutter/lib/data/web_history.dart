import 'dart:async';
import 'dart:js_interop';
import 'dart:ui_web' as ui_web;
import 'package:web/web.dart' as web;
import 'location.dart';

class WebHistory implements BrowserHistory {
  WebHistory() {
    // Only one history writer. Flutter's single-entry web default would
    // otherwise compete with the existing depth-aware WordPerch URLs.
    ui_web.urlStrategy = null;
  }
  StreamSubscription<web.PopStateEvent>? _changes;
  @override
  void listen(HistoryEvent? change) {
    _changes?.cancel();
    _changes = change == null
        ? null
        : web.window.onPopState.listen((event) {
            final target = event.state.dartify();
            change(
              // Wasm exposes JavaScript numbers as doubles even for depths
              // written with int.toJS. Preserve Back's overlay-first behavior.
              target is num &&
                      target.isFinite &&
                      target > 0 &&
                      target == target.truncate()
                  ? target.toInt()
                  : null,
              ReaderLocation.parse(web.window.location.hash),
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
