import 'chat_projects.dart';
import 'chat_shelf.dart';
import 'wire_values.dart';

typedef KnownSource = ({String thread, String title});

class KnownLine {
  KnownLine(this.row)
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
  final Json row;
  final String id, words;
  final bool byReader;
  final List<KnownSource> sources;

  static const shortest = 8, longest = 200;

  KnownLine corrected(String words) =>
      KnownLine({...row, 'text': words, 'byReader': true});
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
  BookSpace(this.row)
    : ai = row['ai'] != false,
      chats = savedChats(items(row, 'chats')),
      chatCount =
          (row['chatCount'] as int? ?? 0) + (row['laterChats'] as int? ?? 0),
      known = items(row, 'known').map(KnownLine.new).toList(),
      laterKnown = row['laterKnown'] as int? ?? 0,
      laterChats = row['laterChats'] as int? ?? 0,
      moved = movedChats(row),
      project = switch (row['project']) {
        final Json project => ChatProject(project),
        _ => null,
      },
      kept = [
        for (final kind in const ['notes', 'highlights'])
          if (row[kind] case final Json found)
            ...items(found, 'newest').map(KeptPassage.new),
      ]..sort((a, b) => b.at.compareTo(a.at)),
      cardsDue = row['cardsDue'] as int? ?? 0;
  final Json row;
  final bool ai;
  final List<SavedChat> chats;
  final List<KnownLine> known;
  final List<KeptPassage> kept;
  final List<MovedChats> moved;
  final ChatProject? project;
  final int chatCount, laterKnown, laterChats, cardsDue;

  bool get knownLater => known.isEmpty && laterKnown > 0;

  BookSpace knowing(List<KnownLine> known) => BookSpace({
    ...row,
    'known': [for (final line in known) line.row],
  });

  BookSpace knowingNothing() =>
      BookSpace({...row, 'known': const <Object>[], 'laterKnown': 0});
}
