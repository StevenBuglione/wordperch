import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/adding/files.dart';
import 'package:wordperch_playground/data/adding/files_device.dart';

void main() {
  late Directory room;
  setUp(() async => room = await Directory.systemTemp.createTemp('adding'));
  tearDown(() => room.delete(recursive: true));

  DeviceAddingFiles files(String owner) =>
      DeviceAddingFiles(owner, support: Future.value(room));

  Future<DeviceAddingFile> picked(String name) async {
    final file = File('${room.path}/$name');
    await file.writeAsBytes(List.generate(10, (i) => i));
    return DeviceAddingFile(file, name, 10);
  }

  const key = 'wp-abcdefgh1234-0-0';

  test('a chosen book is kept for its reader and read in parts', () async {
    await files('ada').keep(key, await picked('river.epub'));
    final kept = await files('ada').kept();
    expect(kept.keys, [key]);
    expect(kept[key]!.name, 'river.epub');
    expect(kept[key]!.bytes, 10);
    expect(await kept[key]!.part(8, 10), [8, 9]);
    expect(await files('ben').kept(), isEmpty);
    await kept[key]!.forget();
    expect(await files('ada').kept(), isEmpty);
  });

  test('a file that is gone or shorter says so', () async {
    final file = await picked('river.epub');
    await expectLater(file.part(5, 20), throwsA(isA<FileLost>()));
    await file.forget();
    await expectLater(file.part(0, 5), throwsA(isA<FileLost>()));
    await file.forget();
  });

  test('nothing is left for the next person', () async {
    await files('ada').keep(key, await picked('river.epub'));
    await forgetAddingFiles(support: Future.value(room));
    expect(await files('ada').kept(), isEmpty);
  });
}
