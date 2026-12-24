import 'dart:typed_data';

import 'wire_values.dart' show ApiFailure;

typedef ImportBook = Future<void> Function(String name, Uint8List bytes);

const bookFiles = ['epub', 'pdf', 'fb2', 'cbz', 'cbr', 'cb7'];
const maxBookBytes = 128 * 1024 * 1024;
const maxPictureBytes = 60 * 1024 * 1024;

class FilesRefused implements Exception {
  const FilesRefused(this.names);
  final List<String> names;
  String get reason {
    final which = names.length == 1 ? names.single : '${names.length} files';
    return 'Couldn’t add $which. Choose EPUB, PDF, FB2 or comic files up to 128 MB.';
  }
}

List<String> acceptedExtensions(String accept) => accept
    .split(',')
    .map((part) => part.trim().toLowerCase())
    .where((part) => part.startsWith('.'))
    .map((part) => part.substring(1))
    .toList();

bool hasExtension(String name, Iterable<String> extensions) {
  final dot = name.lastIndexOf('.');
  return dot > 0 && extensions.contains(name.substring(dot + 1).toLowerCase());
}

void checkChosen(String name, int bytes, List<String> extensions, int limit) {
  if (extensions.isNotEmpty && !hasExtension(name, extensions)) {
    throw const ApiFailure(415, 'unexpected_file_type');
  }
  if (bytes > limit) throw const ApiFailure(413, 'request_too_large');
}

typedef ChosenBooks<T> = ({List<T> books, List<String> refused});

ChosenBooks<T> sortChosenBooks<T>(
  Iterable<T> files,
  String Function(T) name,
  int Function(T) bytes,
) {
  final books = <T>[];
  final refused = <String>[];
  for (final file in files) {
    final size = bytes(file);
    hasExtension(name(file), bookFiles) && size > 0 && size <= maxBookBytes
        ? books.add(file)
        : refused.add(name(file));
  }
  return (books: books, refused: refused);
}
