final _fence = RegExp(r'^\s*(```|~~~)');
final _heading = RegExp(r'^#{1,6}\s');
final _listed = RegExp(r'^\s*([-*+]|\d{1,3}[.)])\s');

List<String> answerSteps(String body) {
  final blocks = <String>[];
  final open = <String>[];
  var fenced = false;
  void close() {
    final block = open.join('\n').trimRight();
    if (block.trim().isNotEmpty) blocks.add(block);
    open.clear();
  }

  for (final line in body.replaceAll('\r\n', '\n').split('\n')) {
    if (_fence.hasMatch(line)) fenced = !fenced;
    if (!fenced && line.trim().isEmpty) {
      close();
    } else {
      open.add(line);
    }
  }
  close();
  final steps = <String>[];
  for (final block in blocks) {
    final last = steps.lastOrNull;
    final named = last != null && _heading.hasMatch(last.split('\n').last);
    final list =
        last != null &&
        _listed.hasMatch(block) &&
        _listed.hasMatch(last.split('\n').last);
    if (named || list) {
      steps.last = '$last\n\n$block';
    } else {
      steps.add(block);
    }
  }
  return steps;
}
