import 'package:flutter_test/flutter_test.dart';

import '../tool/phone_tasks.dart';

void main() {
  final sources = readSources();

  List<String> planted(String path, String Function(String) change) {
    final before = sources[path]!;
    final after = change(before);
    expect(after, isNot(before), reason: 'the example must change $path');
    return phoneTaskProblems({...sources, path: after});
  }

  test('every admin task can be done on a phone', () {
    expect(adminTasks(sources).length, greaterThan(60));
    expect(phoneTaskProblems(sources), isEmpty);
  });

  test('an admin task nobody built for phones is caught', () {
    expect(
      planted(
        operations,
        (code) => code.replaceFirst(
          'enum Operation {',
          "enum Operation {\n  emptyShelf('POST', '/api/v2/admin/empty'),",
        ),
      ),
      ['emptyShelf (/api/v2/admin/empty) has no way to do it on a phone'],
    );
  });

  test('a screen phones stop opening is caught', () {
    expect(
      planted(
        'lib/reader/owner_page.dart',
        (code) => code.replaceAll(
          RegExp(r"^import 'admin/keys\.dart';\n", multiLine: true),
          '',
        ),
      ),
      contains(startsWith('adminApiKeyRevoke ')),
    );
  });

  test('the file pickers that did nothing on phones are caught', () {
    expect(
      planted(
        'lib/data/picker.dart',
        (_) =>
            'Future<Uint8List?> pickFile(String accept, int limit) async => null;\n'
            'void openFreeModels() {}\n',
      ),
      [
        'pickFile in lib/data/picker.dart does nothing on a phone',
        'openFreeModels in lib/data/picker.dart does nothing on a phone',
      ],
    );
    expect(
      planted(
        'lib/data/book_picker.dart',
        (_) =>
            'const supportsBookUpload = false;\n'
            'Future<void> chooseBooks(ImportBook send) async {}\n',
      ),
      [
        'chooseBooks in lib/data/book_picker.dart does nothing on a phone',
        'supportsBookUpload in lib/data/book_picker.dart does nothing on a phone',
      ],
    );
  });

  test('the custom plugins switch hidden outside browsers is caught', () {
    expect(
      planted(
        'lib/reader/admin/plugins.dart',
        (code) => code.replaceFirst(
          'case final Json developer when api.powers.develop)',
          'case final Json developer when kIsWeb)',
        ),
      ),
      [
        'lib/reader/admin/plugins.dart checks kIsWeb, which can hide it on phones',
      ],
    );
  });

  test('a button with an empty action is caught', () {
    expect(
      planted(
        'lib/reader/admin/intelligence.dart',
        (code) =>
            code.replaceFirst('onPressed: openFreeModels', 'onPressed: () {}'),
      ),
      ['lib/reader/admin/intelligence.dart has an onPressed that does nothing'],
    );
  });
}
