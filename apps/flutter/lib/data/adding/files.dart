import 'dart:typed_data';

class FileLost implements Exception {
  const FileLost();
}

abstract interface class AddingFile {
  String get name;
  int get bytes;
  Future<Uint8List> part(int from, int to);
  Future<void> forget();
}

abstract interface class AddingFiles {
  Future<List<AddingFile>> choose({bool several = true});
  Future<AddingFile> keep(String key, AddingFile file);
  Future<Map<String, AddingFile>> kept();
}
