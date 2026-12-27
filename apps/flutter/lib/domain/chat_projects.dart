import 'chat_shelf.dart';
import 'wire_values.dart';

enum BookAccess { open, private, closed }

class ProjectBook {
  ProjectBook(Json row)
    : id = row['id'] as String,
      title = row['title'] as String? ?? '',
      standing = switch (row['standing']) {
        'private' => BookAccess.private,
        'closed' => BookAccess.closed,
        _ => BookAccess.open,
      };
  final String id, title;
  final BookAccess standing;

  ChatVolume get volume => (id: id, title: title);
}

class ChatProject {
  ChatProject(this.row)
    : id = row['id'] as String,
      name = row['name'] as String,
      goal = row['goal'] as String? ?? '',
      books = items(row, 'books').map(ProjectBook.new).toList(),
      chats = row['chatCount'] as int? ?? 0,
      at = DateTime.fromMillisecondsSinceEpoch(row['updatedAt'] as int);
  final Json row;
  final String id, name, goal;
  final List<ProjectBook> books;
  final int chats;
  final DateTime at;

  static const most = 50, mostBooks = 20;
  static const longestName = 80, longestGoal = 200;

  List<ChatVolume> get volumes => [for (final book in books) book.volume];
  bool holds(String book) => books.any((held) => held.id == book);
  bool get full => books.length >= mostBooks;
}

const _projectKey = 'project:';

String projectPlace(String id) => '$_projectKey$id';

String? projectOf(String place) =>
    place.startsWith(_projectKey) ? place.substring(_projectKey.length) : null;

typedef MovedChats = ({String project, String name, int chats});

List<MovedChats> movedChats(Json row) => [
  for (final moved in items(row, 'moved'))
    (
      project: moved['project'] as String,
      name: moved['name'] as String,
      chats: moved['chats'] as int? ?? 0,
    ),
];
