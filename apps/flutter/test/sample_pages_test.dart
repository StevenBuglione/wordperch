import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/domain/wire_values.dart' show Json;
import 'package:wordperch_playground/studio/sample_pages.dart';

void main() {
  test('sample notebook answers have the shape the server promises', () {
    const book = 'river-gate';
    final pages = SamplePages(false, (_) => const []);
    Json ask(String method, String path, [Json input = const {}]) {
      final answer = pages.reply(
        method,
        'me/notebook$path',
        input,
        const {},
        const [
          {'id': book, 'title': 'The River Gate'},
        ],
      )!;
      expect(answer.status, lessThan(300), reason: '$method $path');
      return answer.body as Json;
    }

    wire.NotebookHome.fromJson(ask('GET', ''));
    wire.BookJournal.fromJson(ask('GET', '/books/$book'));
    final found = wire.NotePages.fromJson(ask('GET', '/pages'));
    expect(found.pages, isNotEmpty);
    for (final card in found.pages) {
      wire.NotePage.fromJson(ask('GET', '/pages/${card.id}'));
      wire.NotePageHistory.fromJson(ask('GET', '/pages/${card.id}/changes'));
    }
    final made = wire.NotePageChanged.fromJson(
      ask('POST', '/pages', {
        'operationId': 'make',
        'id': 'made',
        'title': 'Made',
        'kind': 'page',
      }),
    );
    final edited = wire.NotePageChanged.fromJson(
      ask('POST', '/pages/made/changes', {
        'operationId': 'edit',
        'revision': made.page.revision,
        'operations': [
          {
            'type': 'insert',
            'block': {'id': 'line', 'kind': 'paragraph', 'text': 'A line'},
          },
        ],
      }),
    );
    expect(edited.blocks.single.id, 'line');
    final deleted = wire.NotePageChanged.fromJson(ask('DELETE', '/pages/made'));
    wire.NotePageUndone.fromJson(
      ask('POST', '/changes/${deleted.change.id}/undo'),
    );
    final back = wire.NotePage.fromJson(ask('GET', '/pages/made'));
    expect(back.blocks.single.id, 'line');
  });
}
