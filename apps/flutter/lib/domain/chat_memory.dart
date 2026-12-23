import 'chat_shelf.dart';
import 'wire_values.dart';

typedef KnownSource = ({String thread, String title});

class KnownLine {
  KnownLine(Json row)
    : id = row['id'] as String,
      words = row['text'] as String,
      byReader = row['byReader'] == true,
      sources = [
        for (final source in items(row, 'sources'))
          (
            thread: source['thread'] as String,
            title: source['title'] as String? ?? '',
          ),
      ];
  const KnownLine.of(
    this.id,
    this.words, {
    this.byReader = false,
    this.sources = const [],
  });
  final String id, words;
  final bool byReader;
  final List<KnownSource> sources;

  static const longest = 200;

  KnownLine corrected(String words) =>
      KnownLine.of(id, words, byReader: true, sources: sources);
}

class KeptPassage {
  KeptPassage(Json row)
    : id = row['id'] as String,
      quote = row['quote'] as String? ?? '',
      note = row['text'] as String? ?? '',
      chapter = row['chapter'] as int?,
      at = row['updatedAt'] as int;
  final String id, quote, note;
  final int? chapter;
  final int at;
}

class BookSpace {
  BookSpace(Json row)
    : ai = row['ai'] != false,
      chats = savedChats(items(row, 'chats')),
      chatCount = row['chatCount'] as int? ?? 0,
      laterChats = row['laterChats'] as int? ?? 0,
      known = items(row, 'known').map(KnownLine.new).toList(),
      laterKnown = row['laterKnown'] as int? ?? 0,
      highlights = _count(row, 'highlights'),
      notes = _count(row, 'notes'),
      kept = [
        for (final kind in const ['notes', 'highlights'])
          if (row[kind] case final Json found)
            ...items(found, 'newest').map(KeptPassage.new),
      ]..sort((a, b) => b.at.compareTo(a.at)),
      cardsDue = row['cardsDue'] as int? ?? 0;
  final bool ai;
  final List<SavedChat> chats;
  final List<KnownLine> known;
  final List<KeptPassage> kept;
  final int chatCount, laterChats, laterKnown, highlights, notes, cardsDue;

  static int _count(Json row, String kind) =>
      (row[kind] as Json?)?['count'] as int? ?? 0;
}

class ChatProject {
  const ChatProject({
    required this.id,
    required this.name,
    required this.books,
    this.goal,
    this.chats = const {},
    this.known = const [],
  });
  final String id, name;
  final String? goal;
  final List<ChatVolume> books;
  final Set<String> chats;
  final List<KnownLine> known;

  bool holds(SavedChat chat) => chats.contains(chat.id);
}
