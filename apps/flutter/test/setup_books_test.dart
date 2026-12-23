import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/calls.g.dart';
import 'package:wordperch_playground/data/setup_books.dart';
import 'package:wordperch_playground/domain/chosen_files.dart';
import 'package:wordperch_playground/studio/library.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  late Api api;
  setUp(() => api = StudioLibrary('owner').open(tv: false));
  tearDown(() => api.close());

  SetupBooks books(List<String> names, {Exception? afterwards}) => SetupBooks(
    api,
    pick: (send, {progress}) async {
      for (final (index, name) in names.indexed) {
        progress?.call(index, names.length);
        await send(name, Uint8List.fromList([1, 2, 3]));
      }
      if (afterwards != null) throw afterwards;
      return names.length;
    },
  );

  test('chosen books are sent, filed and found', () async {
    final steps = <(int, int)>[];
    final found = await books([
      'one.epub',
      'two.epub',
    ]).addFiles(progress: (done, total) => steps.add((done, total)));
    expect(steps, [(0, 2), (1, 2)]);
    expect(found!.count, 2);
    expect(found.titles, hasLength(2));
    expect(await ApiCalls(api).folderInbox(), isEmpty);
    final libraries = (await ApiCalls(api).adminLibraries()).libraries;
    expect(libraries.where((l) => l.kind == 'managed'), hasLength(1));
  });

  test('adding more books uses the same library', () async {
    await books(['one.epub']).addFiles();
    expect((await books(['two.epub']).addFiles())!.count, 2);
    final libraries = (await ApiCalls(api).adminLibraries()).libraries;
    expect(libraries.where((l) => l.kind == 'managed'), hasLength(1));
  });

  test('choosing nothing changes nothing', () async {
    final before = (await ApiCalls(api).adminLibraries()).libraries.length;
    expect(await books([]).addFiles(), isNull);
    expect((await ApiCalls(api).adminLibraries()).libraries.length, before);
  });

  test('refused files are named without losing the good ones', () async {
    const refused = FilesRefused(['photo.jpg']);
    final found = await books(['one.epub'], afterwards: refused).addFiles();
    expect(found!.count, 1);
    expect(found.refused!.names, ['photo.jpg']);
    await expectLater(
      books([], afterwards: refused).addFiles(),
      throwsA(isA<FilesRefused>()),
    );
  });

  test('a folder on the server becomes a library', () async {
    final setup = books([]);
    expect(await setup.folders(), contains('Archive'));
    await setup.useFolder('Archive');
    final libraries = (await ApiCalls(api).adminLibraries()).libraries;
    expect(libraries.last.kind, 'folder');
    expect(libraries.last.location, 'Archive');
  });
}
