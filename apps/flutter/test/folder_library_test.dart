import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/calls.g.dart';
import 'package:wordperch_playground/data/api/models.g.dart'
    show FolderFile, FolderPatch, FolderEdit;
import 'package:wordperch_playground/studio/library.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  test(
    'Studio inbox requires review and supports a reversible correction',
    () async {
      final api = StudioLibrary('owner').open(tv: false);
      addTearDown(api.close);
      final calls = ApiCalls(api);
      final result = await api.get(
        Operation.adminLibraryAdd,
        body: {'provider': 'managed', 'name': 'Family', 'location': 'Books'},
      );
      final id = ((result['libraries'] as List).last as Json)['id'] as String;
      expect((await calls.adminFolders()).first.directory, 'Archive');
      await calls.folderUpload(
        name_: 'example.epub',
        bytes: Uint8List.fromList([3, 1, 4]),
      );
      final item = (await calls.folderInbox()).single;
      expect(await calls.folderEntries(id: id), isEmpty);
      await calls.folderFile(
        id: id,
        body: FolderFile(name_: item.name_, stamp: item.stamp),
      );
      expect(await calls.folderInbox(), isEmpty);
      expect((await calls.folderScan(id: id)).found, 1);
      final entry = (await calls.folderEntries(id: id)).single;
      await calls.folderCorrect(
        id: id,
        book: entry.id,
        body: const FolderPatch(
          correction: FolderEdit(
            title: 'New title',
            authors: ['An author'],
            series: null,
          ),
        ),
      );
      expect(
        (await calls.folderEntries(id: id)).single.metadata.title,
        'New title',
      );
      await calls.folderCorrect(
        id: id,
        book: entry.id,
        body: const FolderPatch(correction: null),
      );
      expect(
        (await calls.folderEntries(id: id)).single.metadata.title,
        entry.metadata.title,
      );
    },
  );
  test('Studio refuses inbox reads from regular readers', () async {
    final api = StudioLibrary('standard').open(tv: false);
    addTearDown(api.close);
    await expectLater(ApiCalls(api).folderInbox(), throwsA(isA<ApiFailure>()));
  });
}
