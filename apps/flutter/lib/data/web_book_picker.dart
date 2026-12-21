import 'dart:async';
import 'dart:js_interop';

import 'package:web/web.dart' as web;

import 'api.dart';
import 'book_picker.dart' show ImportBook, maxBookBytes;

const supportsBookUpload = true;

Future<void> _files(web.FileList? files, ImportBook send) async {
  if (files == null) return;
  final queue = <web.File>[
    for (var i = 0; i < files.length; i++) ?files.item(i),
  ];
  for (final file in queue) {
    if (file.size > maxBookBytes) {
      throw const ApiFailure(413, 'request_too_large');
    }
    final bytes = (await file.arrayBuffer().toDart).toDart.asUint8List();
    await send(file.name, bytes);
  }
}

Future<void> chooseBooks(ImportBook send) async {
  final input = web.HTMLInputElement()
    ..type = 'file'
    ..multiple = true
    ..accept = '.epub,.pdf,.fb2,.cbz,.cbr,.cb7';
  final result = Completer<web.FileList?>();
  void done(web.FileList? files) {
    if (!result.isCompleted) result.complete(files);
  }

  input.onchange = ((web.Event _) {
    done(input.files);
  }).toJS;
  input.oncancel = ((web.Event _) {
    done(null);
  }).toJS;
  input.click();
  await _files(await result.future, send);
}

void Function() watchBooks(
  ImportBook send,
  void Function(Object error) onError,
) {
  final over = ((web.DragEvent event) {
    if (event.dataTransfer?.files != null) event.preventDefault();
  }).toJS;
  final drop = ((web.DragEvent event) {
    event.preventDefault();
    unawaited(_files(event.dataTransfer?.files, send).catchError(onError));
  }).toJS;
  web.window.addEventListener('dragover', over);
  web.window.addEventListener('drop', drop);
  return () {
    web.window.removeEventListener('dragover', over);
    web.window.removeEventListener('drop', drop);
  };
}
