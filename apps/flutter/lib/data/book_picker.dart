import 'dart:typed_data';

typedef ImportBook = Future<void> Function(String name, Uint8List bytes);
const maxBookBytes = 128 * 1024 * 1024;
const supportsBookUpload = false;
Future<void> chooseBooks(ImportBook send) async {}
void Function() watchBooks(
  ImportBook send,
  void Function(Object error) onError,
) => () {};
