final _ends = RegExp(r'[.!?…。！？]["”’»)]*\s+');

String spokenTail(String text, {int most = 110}) {
  final said = text.trim();
  if (said.length <= most) return said;
  final floor = said.length - most;
  for (final end in _ends.allMatches(said)) {
    if (end.end >= floor && end.end < said.length) {
      return said.substring(end.end);
    }
  }
  final space = said.indexOf(RegExp(r'\s'), floor);
  return '…${said.substring(space < 0 ? floor : space + 1)}';
}
