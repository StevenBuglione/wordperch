import 'dart:async';
import 'dart:js_interop';
import 'dart:typed_data';

import 'package:web/web.dart' as web;

import 'api.dart';

Future<Uint8List?> pickFile(String accept, int limit) async {
  final input = web.HTMLInputElement()
    ..type = 'file'
    ..accept = accept;
  final chosen = Completer<web.File?>();
  void done(web.File? file) {
    if (!chosen.isCompleted) chosen.complete(file);
  }

  input.onchange = ((web.Event _) {
    done(input.files?.item(0));
  }).toJS;
  input.oncancel = ((web.Event _) {
    done(null);
  }).toJS;
  input.click();
  final file = await chosen.future;
  if (file == null) return null;
  if (file.size > limit) throw const ApiFailure(413, 'request_too_large');
  return (await file.arrayBuffer().toDart).toDart.asUint8List();
}

void openFreeModels() => web.window.open(
  'https://openrouter.ai/models?max_price=0',
  '_blank',
  'noopener,noreferrer',
);

@JS('Intl.DateTimeFormat')
extension type _DateFormat._(JSObject _) implements JSObject {
  external _DateFormat();
  external _Options resolvedOptions();
}

extension type _Options(JSObject _) implements JSObject {
  external String get timeZone;
}

String localZone() => _DateFormat().resolvedOptions().timeZone;

Future<Uint8List?> pickFont() =>
    pickFile('.ttf,.otf,.woff,.woff2', 10 * 1024 * 1024);

Future<Uint8List?> pickArchive() =>
    pickFile('.json,.zip,application/json,application/zip', 32 * 1024 * 1024);
