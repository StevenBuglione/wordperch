import 'dart:async';
import 'dart:js_interop';
import 'dart:js_interop_unsafe';

Future<void> openingFinished() async {
  final opening = globalContext['wordperchOpening'];
  if (!opening.isA<JSObject>()) return;
  final done = (opening! as JSObject)['done'];
  if (!done.isA<JSPromise>()) return;
  try {
    await (done! as JSPromise).toDart;
  } on Object {
    return;
  }
}
