import '../data/api/models.g.dart' as wire;

typedef Values = Map<String, String>;

class News {
  News(wire.InboxItem item)
    : id = item.id,
      at = item.at,
      kind = item.kind.wire,
      title = item.title,
      book = item.bookId,
      device = item.deviceId,
      helper = item.helperId,
      unread = item.unread,
      body = item.body;
  final String id, title, body, kind;
  final int at;
  final String? book, device, helper;
  bool get security => kind == 'security';
  final bool unread;
}
