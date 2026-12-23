import 'dart:typed_data';

import '../domain/chosen_files.dart';
import 'device_files.dart';

typedef ImportBook = Future<void> Function(String name, Uint8List bytes);

Future<int> chooseBooks(
  ImportBook send, {
  void Function(int done, int total)? progress,
}) async {
  final files = await chooseDeviceFiles(several: true);
  try {
    final chosen = sortChosenBooks(files, (f) => f.name, (f) => f.size);
    for (final (index, file) in chosen.books.indexed) {
      progress?.call(index, chosen.books.length);
      await send(file.name, await readDeviceFile(file, maxBookBytes));
    }
    if (chosen.refused.isNotEmpty) throw FilesRefused(chosen.refused);
    return chosen.books.length;
  } finally {
    await forgetPickedCopies(files);
  }
}

void Function()? watchBooks(
  ImportBook send,
  void Function(Object error) onError,
) => null;
