class SearchCompletion {
  const SearchCompletion(this.before, this.typed, this.after);
  final String before, typed, after;
  String get whole => '$before$typed$after';

  static const _longest = 30;
  static final _wordEnd = RegExp(r'[\s,;:]');

  static List<SearchCompletion> of(
    String term,
    Iterable<String> names, {
    int most = 4,
  }) {
    final typed = term.trim().toLowerCase();
    if (typed.length < 2) return const [];
    final whole = <String, SearchCompletion>{};
    final words = <String, int>{};
    for (final name in names) {
      final line = name.trim().toLowerCase();
      final at = _start(line, typed);
      if (at < 0) continue;
      final end = at + typed.length;
      final stop = line.indexOf(_wordEnd, end);
      final word = line.substring(at, stop < 0 ? line.length : stop);
      if (line.length <= _longest && line != typed) {
        whole.putIfAbsent(
          line,
          () => SearchCompletion(
            line.substring(0, at),
            typed,
            line.substring(end),
          ),
        );
      }
      if (word != typed) words[word] = (words[word] ?? 0) + 1;
    }
    final shared = [
      for (final MapEntry(:key, :value) in words.entries)
        if (value > 1 && !whole.containsKey(key))
          SearchCompletion('', typed, key.substring(typed.length)),
    ];
    return [...shared.take(1), ...whole.values].take(most).toList();
  }

  static int _start(String line, String typed) {
    var at = line.indexOf(typed);
    while (at > 0 && !' -(\'’'.contains(line[at - 1])) {
      at = line.indexOf(typed, at + 1);
    }
    return at;
  }
}
