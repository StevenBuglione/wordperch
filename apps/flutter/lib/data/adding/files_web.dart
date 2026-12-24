import 'dart:async';
import 'dart:js_interop';
import 'dart:typed_data';

import 'package:web/web.dart' as web;

import '../../domain/arrival.dart';
import 'files.dart';

AddingFiles addingFiles(String owner) => const WebAddingFiles();

Future<void> forgetAddingFiles() async {}

class WebAddingFile implements AddingFile {
  const WebAddingFile(this.file);
  final web.File file;
  @override
  String get name => file.name;
  @override
  int get bytes => file.size;

  @override
  Future<Uint8List> part(int from, int to) async {
    try {
      final slice = await file.slice(from, to).arrayBuffer().toDart;
      return slice.toDart.asUint8List();
    } on Object {
      throw const FileLost();
    }
  }

  @override
  Future<void> forget() async {}
}

class WebAddingFiles implements AddingFiles {
  const WebAddingFiles();

  @override
  Future<List<AddingFile>> choose({bool several = true}) {
    final picked = Completer<List<AddingFile>>();
    final input = web.HTMLInputElement()
      ..type = 'file'
      ..multiple = several
      ..accept = const AddingLimits().formats.map((kind) => '.$kind').join(',');
    void done(web.FileList? files) {
      if (picked.isCompleted) return;
      picked.complete([
        for (var i = 0; i < (files?.length ?? 0); i++)
          if (files!.item(i) case final file?) WebAddingFile(file),
      ]);
    }

    input
      ..onchange = ((web.Event _) => done(input.files)).toJS
      ..oncancel = ((web.Event _) => done(null)).toJS
      ..click();
    return picked.future;
  }

  @override
  Future<AddingFile> keep(String key, AddingFile file) async => file;

  @override
  Future<Map<String, AddingFile>> kept() async => const {};
}
