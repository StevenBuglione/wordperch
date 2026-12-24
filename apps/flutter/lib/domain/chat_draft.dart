import 'chat_attachment.dart';
import 'chat_models.dart';
import 'wire_values.dart';

typedef DraftBook = ({String id, String title});

class QueuedWords {
  const QueuedWords(this.text, this.attachments, this.asked);
  final String text;
  final List<ChatAttachment> attachments;
  final String? asked;

  static QueuedWords? fromJson(Object? json) =>
      json is Json && json['text'] is String
      ? QueuedWords(
          json['text'] as String,
          _attachments(json),
          json['asked'] as String?,
        )
      : null;

  Json toJson() => {
    'text': text,
    'asked': ?asked,
    if (attachments.isNotEmpty)
      'attachments': [for (final item in attachments) item.toJson()],
  };
}

List<ChatAttachment> _attachments(Json json) => [
  for (final item in items(json, 'attachments')) ?ChatAttachment.fromJson(item),
];

class ChatDraft {
  const ChatDraft(
    this.text,
    this.attachments, {
    this.cursor,
    this.book,
    this.model,
    this.queue = const [],
    this.spot = 0,
    this.at,
  });
  final String text;
  final List<ChatAttachment> attachments;
  final int? cursor;
  final DraftBook? book;
  final ModelId? model;
  final List<QueuedWords> queue;
  final double spot;
  final int? at;

  bool get unsent => text.trim().isNotEmpty || attachments.isNotEmpty;
  bool get empty =>
      !unsent && queue.isEmpty && book == null && model == null && spot <= 0;

  bool saysTheSameAs(ChatDraft? other) =>
      text == (other?.text ?? '') &&
      '${_carried()}' ==
          '${other?._carried() ?? const ChatDraft('', [])._carried()}';

  List<Json> _carried() => [
    for (final item in attachments) item.toJson(),
    for (final item in queue) item.toJson(),
  ];

  String get line {
    final words = text.trim().replaceAll(RegExp(r'\s+'), ' ');
    return words.isNotEmpty ? words : attachments.firstOrNull?.title ?? '';
  }

  ChatDraft stamped(ChatDraft? before, int now) => ChatDraft(
    text,
    attachments,
    cursor: cursor,
    book: book,
    model: model,
    queue: queue,
    spot: spot,
    at: !unsent
        ? null
        : before != null && before.line == line
        ? before.at ?? now
        : now,
  );

  static ChatDraft? fromJson(Object? json) {
    if (json is! Json || json['text'] is! String) return null;
    final text = json['text'] as String;
    final cursor = json['cursor'];
    return ChatDraft(
      text,
      _attachments(json),
      cursor: cursor is int && cursor >= 0 && cursor <= text.length
          ? cursor
          : null,
      book: switch (json['book']) {
        {'id': final String id, 'title': final String title} => (
          id: id,
          title: title,
        ),
        _ => null,
      },
      model: switch (json['model']) {
        {'account': String()} => modelId(json['model'] as Json),
        _ => null,
      },
      queue: [
        if (json['queue'] case final List<Object?> rows)
          for (final row in rows) ?QueuedWords.fromJson(row),
      ],
      spot: switch (json['spot']) {
        final num at when at > 0 => at.toDouble(),
        _ => 0,
      },
      at: json['at'] is int ? json['at'] as int : null,
    );
  }

  Json toJson() => {
    'text': text,
    'cursor': ?cursor,
    if (attachments.isNotEmpty)
      'attachments': [for (final item in attachments) item.toJson()],
    if (book case final book?) 'book': {'id': book.id, 'title': book.title},
    if (model case final model?) 'model': choice(model),
    if (queue.isNotEmpty) 'queue': [for (final item in queue) item.toJson()],
    if (spot > 0) 'spot': spot.round(),
    'at': ?at,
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
    next.remove(
      next.entries
              .where((e) => !e.value.unsent && e.value.queue.isEmpty)
              .firstOrNull
              ?.key ??
          next.keys.first,
    );
  }
  return next;
}
