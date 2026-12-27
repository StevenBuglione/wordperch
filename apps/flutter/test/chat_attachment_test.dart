import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/chat_attachment.dart';
import 'package:wordperch_playground/domain/chat_draft.dart';

void main() {
  final long = List.filled(140, 'river').join(' ');

  test('a long paste is lifted out of what was already written', () {
    expect(pastedInto('Look at ', 'Look at $long'), long);
    expect(pastedInto('ab', 'a${long}b'), long);
    expect(pastedInto('Look', 'Look here'), isNull);
    expect(pastedInto(long, 'short'), isNull);
  });

  test('a question carries its action, words and pasted text in order', () {
    expect(
      composedQuestion('  Why? ', [
        ChatAttachment.quote('Only the river had changed.', book: 'b'),
        ChatAttachment.pasted('Pasted words'),
      ], asked: 'Explain this.'),
      'Explain this.\n\nWhy?\n\nPasted words',
    );
  });

  test('a quote keeps its book and chapter, and never splits a character', () {
    final quote = ChatAttachment.quote('🌊' * 1500, book: 'b', chapter: 3);
    expect(quote.body!.length, ChatAttachment.quoteLimit);
    expect(quote.context, containsPair('book', 'b'));
    expect(quote.context, containsPair('upToChapter', 3));
    final odd = ChatAttachment.clip('a${'🌊' * 4}', 4);
    expect(odd, 'a🌊');
  });

  test('a picture from the notebook says where it is kept', () {
    const picture = ChatAttachment(
      kind: AttachmentKind.picture,
      title: 'Who keeps the key',
      scope: 'Picture on “Mara”',
      body: 'Jory hides it from her.',
      book: 'b',
      from: 'page-1/block-2',
    );
    expect(ChatAttachment.fromJson(picture.toJson())!.context, {
      'kind': 'note',
      'label': 'Picture on “Mara”',
      'book': 'b',
      'quote': 'Jory hides it from her.',
      'locator': 'page-1/block-2',
    });
  });

  test('typing after a slash narrows the actions', () {
    expect(ChatAction.matching('/').length, ChatAction.values.length);
    expect(ChatAction.matching('/re'), [ChatAction.recap]);
    expect(ChatAction.matching('/zz'), isEmpty);
  });

  test('drafts survive storage, and the oldest is dropped first', () {
    final draft = ChatDraft('Why?', [ChatAttachment.pasted(long)]);
    final back = ChatDraft.fromJson(draft.toJson())!;
    expect(back.text, 'Why?');
    expect(back.attachments.single.body, long);
    var kept = <String, ChatDraft>{};
    for (final id in ['a', 'b', 'c']) {
      kept = keepDraft(kept, id, draft, most: 2);
    }
    expect(kept.keys, ['b', 'c']);
    expect(keepDraft(kept, 'b', const ChatDraft(' ', [])).keys, ['c']);
  });
}
