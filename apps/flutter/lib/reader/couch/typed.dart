typedef TakeWords = void Function(String words);

class TypedWords {
  final _takers = <TakeWords>[];

  void open(TakeWords take) => _takers.add(take);
  void close(TakeWords take) => _takers.remove(take);

  bool get wanted => _takers.isNotEmpty;

  bool give(String words) {
    final said = words.trim();
    final take = _takers.lastOrNull;
    if (said.isEmpty || take == null) return false;
    take(said);
    return true;
  }
}
