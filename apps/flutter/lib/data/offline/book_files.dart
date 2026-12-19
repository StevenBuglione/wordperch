abstract interface class BookFiles {
  Future<String?> read(String name);
  Future<void> put(String name, String contents);
  Future<void> remove(String name);
}

String fileName(String name) {
  if (RegExp(
    r'^(fonts-[a-zA-Z0-9_-]{1,186}[.]json|font-[a-zA-Z0-9_-]{16}[.]font)$',
  ).hasMatch(name)) {
    return name;
  }
  if (!RegExp(r'^(book|page)-[a-zA-Z0-9_-]{1,186}$').hasMatch(name)) {
    throw ArgumentError('Invalid download name');
  }
  return name;
}
