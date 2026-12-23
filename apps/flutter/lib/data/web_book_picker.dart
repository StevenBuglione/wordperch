import 'dart:async';
import 'dart:js_interop';

import 'package:web/web.dart' as web;

import '../domain/chosen_files.dart';
import 'book_picker.dart' show ImportBook;

Future<int> _files(
  web.FileList? files,
  ImportBook send, [
  void Function(int done, int total)? progress,
]) async {
  if (files == null) return 0;
  final queue = <web.File>[
    for (var i = 0; i < files.length; i++) ?files.item(i),
  ];
  final chosen = sortChosenBooks(queue, (f) => f.name, (f) => f.size);
  for (final (index, file) in chosen.books.indexed) {
    progress?.call(index, chosen.books.length);
    final bytes = (await file.arrayBuffer().toDart).toDart.asUint8List();
    await send(file.name, bytes);
  }
  if (chosen.refused.isNotEmpty) throw FilesRefused(chosen.refused);
  return chosen.books.length;
}

Future<int> chooseBooks(
  ImportBook send, {
  void Function(int done, int total)? progress,
}) async {
  final input = web.HTMLInputElement()
    ..type = 'file'
    ..multiple = true
    ..accept = bookFiles.map((kind) => '.$kind').join(',');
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
  return _files(await result.future, send, progress);
}

void Function()? watchBooks(
  ImportBook send,
  void Function(Object error) onError,
) {
  final over = ((web.DragEvent event) {
    if (event.dataTransfer?.files != null) event.preventDefault();
  }).toJS;
  final drop = ((web.DragEvent event) {
    event.preventDefault();
    unawaited(
      _files(event.dataTransfer?.files, send).then((_) {}, onError: onError),
    );
  }).toJS;
  web.window.addEventListener('dragover', over);
  web.window.addEventListener('drop', drop);
  return () {
    web.window.removeEventListener('dragover', over);
    web.window.removeEventListener('drop', drop);
  };
}
