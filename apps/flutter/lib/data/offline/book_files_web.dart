import 'dart:js_interop';

import 'book_files.dart';

@JS('wordperchBookFile')
external JSPromise<JSString?> _file(
  JSString name,
  JSString operation,
  JSString? value,
);

class DeviceFiles implements BookFiles {
  @override
  Future<String?> read(String name) async =>
      (await _file(fileName(name).toJS, 'get'.toJS, null).toDart)?.toDart;
  @override
  Future<void> put(String name, String contents) async {
    await _file(fileName(name).toJS, 'put'.toJS, contents.toJS).toDart;
  }

  @override
  Future<void> remove(String name) async {
    await _file(fileName(name).toJS, 'delete'.toJS, null).toDart;
  }
}
