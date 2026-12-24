import 'dart:js_interop';
import 'dart:js_interop_unsafe';

import 'page_opening.dart';

extension type _Opening(JSObject _) implements JSObject {
  external double clock();
  external void hold();
  external void warmed(String step, int milliseconds);
  external JSPromise<JSAny?> get done;
  external JSPromise<JSAny?> finish(bool whole);
}

class WebOpening implements PageOpening {
  WebOpening._(this._page);
  final _Opening _page;

  static WebOpening? find() => switch (globalContext['wordperchOpening']) {
    final JSObject page => WebOpening._(_Opening(page)).._page.hold(),
    _ => null,
  };

  @override
  bool tries(String step) => switch (globalContext['wpWarm']) {
    final JSString only => only.toDart.split(',').contains(step),
    _ => true,
  };

  @override
  double get clock => _page.clock();

  @override
  void warmed(String step, int milliseconds) =>
      _page.warmed(step, milliseconds);

  @override
  Future<void> get gone => _page.done.toDart;

  @override
  Future<void> finish({required bool whole}) => _page.finish(whole).toDart;
}
