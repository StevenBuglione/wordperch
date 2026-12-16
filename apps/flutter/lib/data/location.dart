/// A location contains the public part of a Kotlin WebRouter address.
/// Passage text, owner codes and arbitrarily supplied query parameters never
/// become part of a new history entry.
class ReaderLocation {
  const ReaderLocation(this.parts, [this.title = '']);
  final List<String> parts;
  final String title;
  ReaderLocation get public =>
      key == 'ask' ? ReaderLocation(parts.take(2).toList(), title) : this;
  String get hash => '#/${parts.map(Uri.encodeComponent).join('/')}';
  String get key => parts.firstOrNull ?? 'home';
  String? get id => parts.elementAtOrNull(1);
  static const home = ReaderLocation([]);
  static const setup = ReaderLocation(['setup'], 'Setup');
  static const signIn = ReaderLocation(['signin'], 'Sign in');
  static const admin = ReaderLocation(['admin'], 'Administration');
  static ReaderLocation parse(String fragment) {
    final path = fragment.startsWith('#') ? fragment.substring(1) : fragment;
    final uri = Uri.tryParse(path);
    if (uri == null || uri.hasScheme || uri.hasAuthority) return home;
    try {
      final parts = uri.pathSegments.where((s) => s.isNotEmpty).toList();
      if (parts.isEmpty ||
          parts.any(
            (s) => s == '.' || s == '..' || RegExp(r'[\x00-\x1F]').hasMatch(s),
          )) {
        return home;
      }
      final first = parts.first;
      if (first == 'search') {
        final query = parts.elementAtOrNull(1) ?? uri.queryParameters['q'];
        return ReaderLocation([
          'search',
          if (query != null && query.trim().isNotEmpty) query,
        ]);
      }
      if (first == 'shelf') {
        if (parts.length == 2 && parts.last == 'upnext') {
          return ReaderLocation(parts);
        }
        if (parts.length < 3 ||
            !const {
              'author',
              'series',
              'list',
              'upnext',
              'shelf',
            }.contains(parts[1])) {
          return home;
        }
        return ReaderLocation(parts.take(4).toList());
      }
      if (first == 'read') parts[0] = 'reader';
      if (const {
            'book',
            'reader',
            'finish-note',
            'remote',
            'note-history',
            'place-notes',
            'finished',
          }.contains(parts.first) &&
          parts.length < 2) {
        return home;
      }
      if (first == 'debrief' && parts.length < 3) return home;
      if (!const {
        'library',
        'notebook',
        'settings',
        'authors',
        'series',
        'inbox',
        'chats',
        'book',
        'reader',
        'ask',
        'setup',
        'admin',
        'signin',
        'note-suggestions',
        'finish-note',
        'remote',
        'note-history',
        'place-notes',
        'finished',
        'debrief',
        'highlights',
        'export',
      }.contains(parts.first)) {
        return home;
      }
      return ReaderLocation(parts);
    } on FormatException {
      return home;
    }
  }
}

typedef Visit = Future<void> Function(ReaderLocation location);
typedef HistoryEvent = void Function(int? depth, ReaderLocation location);

abstract interface class BrowserHistory {
  void listen(HistoryEvent? change);
  void replace(int depth, ReaderLocation location);
  void push(int depth, ReaderLocation location);
  void go(int steps);
}
