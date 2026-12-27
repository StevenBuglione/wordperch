import 'chat_draft.dart';
import 'chat_projects.dart';
import 'plain_line.dart';
import 'wire_values.dart';

const untitledChat = 'New conversation';
const unansweredChat = 'No answer yet', drawnAnswer = 'A picture card';

typedef ChatVolume = ({String? id, String title});

class SavedChat {
  SavedChat(this.row)
    : id = row['id'] as String,
      title = (row['title'] as String? ?? '').trim(),
      later = row['later'] == true,
      begun = row['begun'] == true,
      at = DateTime.fromMillisecondsSinceEpoch(row['updatedAt'] as int),
      pinned = row['pinned'] == true,
      live = row['liveTask'] != null,
      unread = row['unread'] == true,
      found = plainLine(row['match'] as String?),
      draft = row['draft'] as String?,
      said = row['later'] == true
          ? null
          : _said(row['preview'] as String?, row['mode'] as String?),
      project = row['project'] as String?,
      projectName = row['projectName'] as String?,
      books = _books(row);

  factory SavedChat.begun(String key, ChatDraft draft) => SavedChat({
    'id': key,
    'begun': true,
    'draft': draft.line,
    'updatedAt': draft.at ?? 0,
    'project': ?projectOf(key),
    if (draft.book case (:final id, :final title)) ...{
      'book': id,
      'bookTitle': title,
    },
  });
  final Json row;
  final String id, title;
  final DateTime at;
  final bool pinned, live, unread, later, begun;
  final String? said, found, draft, project, projectName;
  final List<ChatVolume> books;

  bool about(String book) => books.any((b) => b.id == book);

  bool matches(String words) {
    final wanted = words.trim().toLowerCase();
    return wanted.isEmpty ||
        [
          title,
          ?draft,
          ?said,
          ?found,
          ?projectName,
          for (final book in books) book.title,
        ].any((line) => line.toLowerCase().contains(wanted));
  }

  SavedChat change({
    String? title,
    bool? pinned,
    bool? unread,
    String? draft,
    ({String id, String name})? project,
    bool alone = false,
  }) => SavedChat({
    ...row,
    'title': ?title,
    'pinned': ?pinned,
    'unread': ?unread,
    'draft': ?draft,
    if (project != null) ...{
      'project': project.id,
      'projectName': project.name,
    },
    if (alone) ...{'project': null, 'projectName': null},
  });

  static List<ChatVolume> _books(Json row) {
    final several = items(row, 'books');
    if (several.isNotEmpty) {
      return [
        for (final book in several)
          (id: book['id'] as String?, title: book['title'] as String),
      ];
    }
    final title = row['bookTitle'] as String?;
    return [if (title != null) (id: row['book'] as String?, title: title)];
  }

  static String? _said(String? preview, String? mode) {
    if (preview == null || mode == null) return null;
    final label = mode == 'xray'
        ? 'X-Ray'
        : mode.isEmpty
        ? ''
        : '${mode[0].toUpperCase()}${mode.substring(1)}';
    if (preview == label) return null;
    final lead = '$label · ';
    return plainLine(
      _ended(
        preview.startsWith(lead) ? preview.substring(lead.length) : preview,
      ),
    );
  }
}

final _sentence = RegExp(
  r'(?<!\b(?:Mr|Mrs|Ms|Dr|St|Sr|Sra|Jr|vs|etc|No))[.!?…]+["”’»)]*(?=\s)',
);

const _longestPreview = 160;
final _stopped = RegExp(r'[.!?…]+["”’»)]*\s*$');
final _lastWord = RegExp(r'\s+[\p{L}\p{N}’-]*$', unicode: true);
final _loose = RegExp(r'[\s,;:–—-]+$');

String _ended(String line) {
  if (line.length < _longestPreview || line.contains(_stopped)) return line;
  final whole = line.replaceFirst(_lastWord, '').replaceFirst(_loose, '');
  return '$whole…';
}

String gist(String line, {int limit = 96}) {
  if (line.length <= limit) return line;
  final end = _sentence
      .allMatches(line)
      .map((match) => match.end)
      .where((end) => end <= limit)
      .lastOrNull;
  return end == null || end < 40 ? line : line.substring(0, end);
}

enum ChatAge { pinned, recent, month }

typedef ChatSpan = ({ChatAge age, DateTime? month, List<SavedChat> chats});

List<SavedChat> savedChats(Iterable<Json> rows) => [
  for (final row in rows)
    if (row['archived'] != true) SavedChat(row),
]..sort((a, b) => b.at.compareTo(a.at));

List<ChatSpan> chatSpans(Iterable<SavedChat> chats, DateTime now) {
  final spans = <ChatSpan>[];
  final pinned = [
    for (final chat in chats)
      if (chat.pinned) chat,
  ];
  if (pinned.isNotEmpty) {
    spans.add((age: ChatAge.pinned, month: null, chats: pinned));
  }
  for (final chat in chats) {
    if (chat.pinned) continue;
    final recent = chat.begun || daysSince(chat.at, now) < 7;
    final age = recent ? ChatAge.recent : ChatAge.month;
    final month = recent ? null : DateTime(chat.at.year, chat.at.month);
    final last = spans.lastOrNull;
    if (last != null && last.age == age && last.month == month) {
      last.chats.add(chat);
    } else {
      spans.add((age: age, month: month, chats: [chat]));
    }
  }
  return spans;
}

bool startsNewDay(int? before, int at) =>
    before != null &&
    daysSince(
          DateTime.fromMillisecondsSinceEpoch(before),
          DateTime.fromMillisecondsSinceEpoch(at),
        ) >
        0;

int daysSince(DateTime at, DateTime now) => DateTime.utc(
  now.year,
  now.month,
  now.day,
).difference(DateTime.utc(at.year, at.month, at.day)).inDays;

class ChatGroup {
  ChatGroup(this.books, this.chats);
  final List<ChatVolume> books;
  final List<SavedChat> chats;

  String? get book => books.length == 1 ? books.first.id : null;
  bool get pinned => chats.any((chat) => chat.pinned);
  DateTime get at =>
      chats.map((c) => c.at).reduce((a, b) => a.isAfter(b) ? a : b);

  GroupFace get face => showing(0);

  GroupFace showing(int more) {
    int rank(SavedChat chat) => chat.begun
        ? 0
        : chat.draft != null
        ? 1
        : chat.unread
        ? 2
        : chat.live
        ? 3
        : chat.later
        ? 5
        : 4;
    final lead = chats.reduce((a, b) {
      final order = rank(a) - rank(b);
      return order < 0 || order == 0 && !b.at.isAfter(a.at) ? a : b;
    });
    final others = chats.where((chat) => !identical(chat, lead));
    final kept = [...others.where((chat) => chat.pinned)];
    final loose = [...others.where((chat) => !chat.pinned)]
      ..sort((a, b) {
        final order = rank(a) - rank(b);
        return order != 0 ? order : b.at.compareTo(a.at);
      });
    final next = loose.take(more).toList();
    final rest = loose.skip(more);
    final drafts = rest.where((chat) => chat.draft != null).length;
    return (
      lead: lead,
      next: next,
      pinned: kept,
      rest: rest.length,
      drafts: drafts,
      unread: rest.where((c) => c.draft == null && c.unread).length,
    );
  }
}

typedef GroupFace = ({
  SavedChat lead,
  List<SavedChat> next,
  List<SavedChat> pinned,
  int rest,
  int drafts,
  int unread,
});

List<ChatGroup> chatGroupsByBook(Iterable<SavedChat> chats) {
  final found = <String, ChatGroup>{};
  for (final chat in chats) {
    if (chat.project != null) continue;
    final names = [for (final book in chat.books) book.id ?? book.title]
      ..sort();
    (found[names.join('\n')] ??= ChatGroup(chat.books, [])).chats.add(chat);
  }
  int first(bool a, bool b) => a == b ? 0 : (a ? -1 : 1);
  final latest = found.values.fold<ChatGroup?>(
    null,
    (best, group) => best == null || group.at.isAfter(best.at) ? group : best,
  );
  for (final group in found.values) {
    group.chats.sort((a, b) {
      if (a.begun != b.begun) return first(a.begun, b.begun);
      final kept = first(a.pinned, b.pinned);
      return kept != 0 ? kept : b.at.compareTo(a.at);
    });
  }
  return found.values.toList()..sort((a, b) {
    final lead = first(identical(a, latest), identical(b, latest));
    if (lead != 0) return lead;
    final kept = first(a.pinned, b.pinned);
    return kept != 0 ? kept : b.at.compareTo(a.at);
  });
}

typedef GroupSpan = ({DateTime? month, List<ChatGroup> groups});

List<GroupSpan> groupSpans(Iterable<ChatGroup> groups, DateTime now) {
  final spans = <GroupSpan>[];
  for (final group in groups) {
    final at = group.at;
    final near = group.pinned || daysSince(at, now) < 7;
    final month = near ? null : DateTime(at.year, at.month);
    final last = spans.lastOrNull;
    if (last != null && last.month == month) {
      last.groups.add(group);
    } else {
      spans.add((month: month, groups: [group]));
    }
  }
  return spans;
}

List<(int, int)> foundIn(String line, String words) {
  final wanted = words.trim().toLowerCase();
  if (wanted.isEmpty) return const [];
  final text = line.toLowerCase();
  if (text.length != line.length) return const [];
  final result = <(int, int)>[];
  for (
    var at = text.indexOf(wanted);
    at >= 0;
    at = text.indexOf(wanted, at + wanted.length)
  ) {
    result.add((at, at + wanted.length));
  }
  return result;
}

String windowed(String line, String words, {int before = 24}) {
  final first = foundIn(line, words).firstOrNull;
  if (first == null || first.$1 <= before) return line;
  final space = line.indexOf(' ', first.$1 - before);
  final from = space < 0 || space >= first.$1 ? first.$1 : space + 1;
  return '…${line.substring(from)}';
}
