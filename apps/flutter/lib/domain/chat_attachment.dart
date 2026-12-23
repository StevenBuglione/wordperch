import 'wire_values.dart';

enum AttachmentKind { passage, highlight, book, photo, file, paste }

class ChatAttachment {
  const ChatAttachment({
    required this.kind,
    required this.title,
    this.scope,
    this.body,
    this.book,
    this.chapter,
  });

  factory ChatAttachment.quote(String words, {String? book, int? chapter}) =>
      ChatAttachment(
        kind: AttachmentKind.passage,
        title: excerpt(words),
        body: clip(words.trim(), quoteLimit),
        book: book,
        chapter: chapter,
      );

  factory ChatAttachment.pasted(String words) => ChatAttachment(
    kind: AttachmentKind.paste,
    title: excerpt(words),
    body: words,
  );

  static ChatAttachment? fromJson(Json json) {
    final kind = AttachmentKind.values
        .where((k) => k.name == json['kind'])
        .firstOrNull;
    final title = json['title'];
    if (kind == null || title is! String) return null;
    return ChatAttachment(
      kind: kind,
      title: title,
      scope: json['scope'] as String?,
      body: json['body'] as String?,
      book: json['book'] as String?,
      chapter: json['chapter'] as int?,
    );
  }

  static const quoteLimit = 2000, most = 10;

  static String clip(String value, int max) {
    if (value.length <= max) return value;
    final at = value.codeUnitAt(max - 1) & 0xfc00 == 0xd800 ? max - 1 : max;
    return value.substring(0, at);
  }

  static String excerpt(String words) {
    final line = words.trim().replaceAll(RegExp(r'\s+'), ' ');
    return line.length <= 80 ? line : '${clip(line, 79).trimRight()}…';
  }

  final AttachmentKind kind;
  final String title;
  final String? scope, body, book;
  final int? chapter;

  bool get quoted =>
      kind == AttachmentKind.passage || kind == AttachmentKind.highlight;

  int get wordCount => RegExp(r'\S+').allMatches(body ?? '').length;

  Json? get context => quoted && body != null
      ? {
          'kind': 'selection',
          'label': scope ?? 'Selected passage',
          'book': ?book,
          'upToChapter': ?chapter,
          'quote': body,
        }
      : kind == AttachmentKind.book && book != null
      ? {'kind': 'book', 'label': title, 'book': book}
      : null;

  Json toJson() => {
    'kind': kind.name,
    'title': title,
    'scope': ?scope,
    'body': ?body,
    'book': ?book,
    'chapter': ?chapter,
  };
}

bool longPaste(String words) =>
    words.length >= 700 || '\n'.allMatches(words).length >= 14;

String? pastedInto(String before, String after) {
  if (after.length <= before.length) return null;
  final most = before.length;
  var head = 0;
  while (head < most && before.codeUnitAt(head) == after.codeUnitAt(head)) {
    head++;
  }
  var tail = 0;
  while (tail < most - head &&
      before.codeUnitAt(before.length - 1 - tail) ==
          after.codeUnitAt(after.length - 1 - tail)) {
    tail++;
  }
  final added = after.substring(head, after.length - tail);
  return longPaste(added) ? added : null;
}

String composedQuestion(
  String written,
  Iterable<ChatAttachment> attachments, {
  String? action,
}) => [
  ?action,
  if (written.trim().isNotEmpty) written.trim(),
  for (final item in attachments)
    if (item.kind == AttachmentKind.paste) item.body!.trim(),
].join('\n\n');

enum ChatAction {
  recap('recap', 'Catch me up on the story so far.'),
  quiz('quiz', 'Quiz me on what I’ve read, one question at a time.'),
  people('xray', 'Who’s who so far? Just the people I’ve met.'),
  explain('explain', 'Explain this in plain words.');

  const ChatAction(this.command, this.prompt);
  final String command, prompt;

  static Iterable<ChatAction> matching(String typed) {
    final word = typed.replaceFirst('/', '').trim().toLowerCase();
    return values.where((action) => action.command.startsWith(word));
  }
}

class ChatDraft {
  const ChatDraft(this.text, this.attachments);
  final String text;
  final List<ChatAttachment> attachments;
  bool get empty => text.trim().isEmpty && attachments.isEmpty;

  static ChatDraft? fromJson(Object? json) {
    if (json is! Json || json['text'] is! String) return null;
    return ChatDraft(json['text'] as String, [
      for (final item in items(json, 'attachments'))
        ?ChatAttachment.fromJson(item),
    ]);
  }

  Json toJson() => {
    'text': text,
    if (attachments.isNotEmpty)
      'attachments': [for (final item in attachments) item.toJson()],
  };
}

Map<String, ChatDraft> keepDraft(
  Map<String, ChatDraft> drafts,
  String thread,
  ChatDraft draft, {
  int most = 30,
}) {
  final next = {...drafts}..remove(thread);
  if (!draft.empty) next[thread] = draft;
  while (next.length > most) {
    next.remove(next.keys.first);
  }
  return next;
}
