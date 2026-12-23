import '../domain/chosen_files.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show FolderFile, NewLibrary;
import 'book_picker.dart' if (dart.library.js_interop) 'web_book_picker.dart';

class BooksFound {
  const BooksFound(this.count, this.titles, {this.refused});
  final int count;
  final List<String> titles;
  final FilesRefused? refused;
}

typedef SetupBookPicker =
    Future<int> Function(
      ImportBook send, {
      void Function(int done, int total)? progress,
    });

class SetupBooks {
  SetupBooks(Api api, {this.pick = chooseBooks}) : _calls = ApiCalls(api);
  final ApiCalls _calls;
  final SetupBookPicker pick;
  static const names = ['Books', 'My books', 'WordPerch books'];

  Future<List<String>> folders() async {
    try {
      return [
        for (final folder in await _calls.adminFolders())
          if (folder.connection == null) folder.directory,
      ];
    } on ApiFailure catch (e) {
      if (e.code == 'folder_unavailable') return const [];
      rethrow;
    }
  }

  Future<BooksFound> useFolder(String folder) async {
    final id = await _add('folder', folder, folder);
    return _found(id);
  }

  Future<BooksFound?> addFiles({
    void Function(int done, int total)? progress,
  }) async {
    String? library;
    FilesRefused? refused;
    Object? failure;
    StackTrace? trace;
    try {
      await pick((name, bytes) async {
        library ??= await _writable();
        await _send(library!, name, () async {
          await _calls.folderUpload(name_: name, bytes: bytes);
        });
      }, progress: progress);
    } on FilesRefused catch (e) {
      refused = e;
    } on Object catch (e, stack) {
      failure = e;
      trace = stack;
    }
    final id = library;
    if (id == null) {
      if (refused != null) throw refused;
      if (failure != null) Error.throwWithStackTrace(failure, trace!);
      return null;
    }
    final found = await _found(id, refused: refused);
    if (failure != null) Error.throwWithStackTrace(failure, trace!);
    return found;
  }

  Future<void> _send(
    String library,
    String name,
    Future<void> Function() upload,
  ) async {
    await _keep(upload);
    final waiting = (await _calls.folderInbox())
        .where((file) => file.name_ == name)
        .firstOrNull;
    if (waiting == null) throw const ApiFailure(409, 'folder_changed');
    await _keep(
      () => _calls.folderFile(
        id: library,
        body: FolderFile(name_: name, stamp: waiting.stamp),
      ),
    );
  }

  Future<void> _keep(Future<Object?> Function() step) async {
    try {
      await step();
    } on ApiFailure catch (e) {
      if (e.code != 'file_exists') rethrow;
    }
  }

  Future<String> _writable() async {
    final libraries = (await _calls.adminLibraries()).libraries;
    final own = libraries.where((l) => l.kind == 'managed').firstOrNull;
    if (own != null) return own.id;
    for (final name in names) {
      try {
        return await _add('managed', name, name);
      } on ApiFailure catch (e) {
        if (e.code != 'library_exists' || name == names.last) rethrow;
      }
    }
    throw const ApiFailure(409, 'library_exists');
  }

  Future<String> _add(String provider, String name, String location) async {
    final before = {
      for (final library in (await _calls.adminLibraries()).libraries)
        library.id,
    };
    final after = await _calls.adminLibraryAdd(
      body: NewLibrary(provider: provider, name_: name, location: location),
    );
    return after.libraries.firstWhere((l) => !before.contains(l.id)).id;
  }

  Future<BooksFound> _found(String id, {FilesRefused? refused}) async {
    var scan = await _calls.folderScan(id: id);
    while (scan.remaining > 0) {
      final next = await _calls.folderScan(id: id);
      if (next.remaining >= scan.remaining) break;
      scan = next;
    }
    final entries = await _calls.folderEntries(id: id);
    return BooksFound(entries.length, [
      for (final entry in entries.take(5)) entry.metadata.title,
    ], refused: refused);
  }
}
