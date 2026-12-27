import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/chosen_files.dart';
import 'package:wordperch_playground/domain/free_models_page.dart';
import 'package:wordperch_playground/domain/wire_values.dart' show ApiFailure;
import 'package:wordperch_playground/reader/components.dart';

Matcher refusedWith(int status, String code) => throwsA(
  isA<ApiFailure>()
      .having((e) => e.status, 'status', status)
      .having((e) => e.code, 'code', code),
);

void main() {
  test('only extensions are read from an accept list', () {
    expect(acceptedExtensions('.wasm,application/wasm'), ['wasm']);
    expect(acceptedExtensions(' .EPUB , .pdf'), ['epub', 'pdf']);
    expect(acceptedExtensions('image/*'), isEmpty);
  });

  test('a plugin of the wrong type or size is refused before it is read', () {
    const wasm = ['wasm'];
    checkChosen('notes.WASM', 64, wasm, 64);
    checkChosen('anything', 64, const [], 64);
    expect(
      () => checkChosen('notes.jar', 1, wasm, 64),
      refusedWith(415, 'unexpected_file_type'),
    );
    expect(
      () => checkChosen('.wasm', 1, wasm, 64),
      refusedWith(415, 'unexpected_file_type'),
    );
    expect(
      () => checkChosen('notes.wasm', 65, wasm, 64),
      refusedWith(413, 'request_too_large'),
    );
  });

  test('good books are kept and the rest are named', () {
    final chosen = sortChosenBooks(
      [
        ('Persuasion.epub', 10),
        ('Atlas.PDF', maxBookBytes),
        ('Holiday.jpg', 10),
        ('Empty.epub', 0),
        ('Huge.cbz', maxBookBytes + 1),
        ('README', 10),
      ],
      (file) => file.$1,
      (file) => file.$2,
    );
    expect(chosen.books.map((file) => file.$1), [
      'Persuasion.epub',
      'Atlas.PDF',
    ]);
    expect(chosen.refused, ['Holiday.jpg', 'Empty.epub', 'Huge.cbz', 'README']);
    expect(
      humanError(const FilesRefused(['Holiday.jpg'])),
      startsWith('Couldn’t add Holiday.jpg.'),
    );
    expect(
      humanError(FilesRefused(chosen.refused)),
      startsWith('Couldn’t add 4 files.'),
    );
  });

  test('the free models link shows only free models', () {
    expect(
      freeModelsPage.toString(),
      'https://openrouter.ai/models?max_price=0',
    );
  });
}
