import 'dart:js_interop';
import 'dart:js_interop_unsafe';

enum Browser { keeps, refuses, hasNoDatabase }

class BrowserQueues {
  final entries = <String, String>{};
  Browser browser = Browser.keeps;
  bool olderBuildWrote = true;

  JSPromise<JSAny?> _refused() => Future<JSAny?>.error(StateError('shut')).toJS;

  void _put(JSArray<JSString?> pairs, void Function(String, String?) set) {
    final flat = pairs.toDart;
    for (var i = 0; i < flat.length; i += 2) {
      set(flat[i]!.toDart, flat[i + 1]?.toDart);
    }
  }

  void install() {
    final storage = globalContext['localStorage']! as JSObject;
    globalContext['wordperchQueues'] = JSObject()
      ..['turn'] = ((JSFunction work, JSBoolean counted, JSFunction alone) {
        if (browser == Browser.refuses) return _refused();
        try {
          if (browser == Browser.hasNoDatabase) {
            alone.callAsFunction();
            return Future<JSAny?>.value().toJS;
          }
          final held = [
            for (final MapEntry(:key, :value) in entries.entries) ...[
              key.toJS,
              value.toJS,
            ],
          ].toJS;
          final answer =
              work.callAsFunction(null, held, olderBuildWrote.toJS)!
                  as JSObject;
          olderBuildWrote = false;
          _put(answer['put']! as JSArray<JSString?>, (name, value) {
            value == null ? entries.remove(name) : entries[name] = value;
          });
          _put(answer['copy']! as JSArray<JSString?>, (name, value) {
            value == null
                ? storage.callMethod<JSAny?>('removeItem'.toJS, name.toJS)
                : storage.callMethod<JSAny?>(
                    'setItem'.toJS,
                    name.toJS,
                    value.toJS,
                  );
          });
        } on Object catch (_) {
          return _refused();
        }
        return Future<JSAny?>.value().toJS;
      }).toJS
      ..['send'] =
          ((JSString kind, JSFunction work) => browser == Browser.refuses
                  ? _refused()
                  : work.callAsFunction()! as JSPromise<JSAny?>)
              .toJS;
  }
}
