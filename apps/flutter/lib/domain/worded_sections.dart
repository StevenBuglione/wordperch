class WordedSections {
  const WordedSections(this.count, this.hasWords);
  final int count;
  final bool Function(int section) hasWords;

  int? after(int section) {
    for (var i = section + 1; i < count; i++) {
      if (hasWords(i)) return i;
    }
    return null;
  }

  int? before(int section) {
    for (var i = section - 1; i >= 0; i--) {
      if (hasWords(i)) return i;
    }
    return null;
  }

  (int, int) landing(int section, int offset) {
    if (hasWords(section)) return (section, offset);
    final next = after(section), last = before(section);
    if (last != null && (offset < 0 || next == null)) return (last, -1);
    return next == null ? (section, offset) : (next, 0);
  }
}
