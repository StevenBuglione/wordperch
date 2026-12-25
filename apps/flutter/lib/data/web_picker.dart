import 'dart:async';
import 'dart:js_interop';
import 'dart:typed_data';

import 'package:web/web.dart' as web;

import '../domain/chosen_files.dart';
import '../domain/free_models_page.dart';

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
  checkChosen(file.name, file.size, acceptedExtensions(accept), limit);
  return (await file.arrayBuffer().toDart).toDart.asUint8List();
}

Future<Uint8List?> pickPicture() =>
    pickFile('image/jpeg,image/png,image/webp', maxPictureBytes);

Future<Uint8List?> pickPictureFile() => pickPicture();

void openFreeModels() =>
    web.window.open(freeModelsPage.toString(), '_blank', 'noopener,noreferrer');

Future<Uint8List?> pickFont() =>
    pickFile('.ttf,.otf,.woff,.woff2', 10 * 1024 * 1024);

Future<Uint8List?> pickArchive() =>
    pickFile('.json,.zip,application/json,application/zip', 32 * 1024 * 1024);
