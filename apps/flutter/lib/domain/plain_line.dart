final _breaks = RegExp(r'<br\s*/?>', caseSensitive: false);
final _links = RegExp(r'!?\[([^\]]*)\]\([^)]*\)');
final _marks = RegExp(
  r'\s*\[\s*[ckp]?\d{1,3}(?:\s*[,;]\s*[ckp]?\d{1,3})*\s*\]',
);
final _leads = RegExp(
  r'^(?:\s*(?:#{1,6}|>|[-*+]|\d{1,3}[.)]|\[[ xX]\])(?:\s+|$))+',
);
final _runs = RegExp(r'`+|\*\*+|__+|~~+');
final _stars = RegExp(r'\*([^\s*](?:[^*]*[^\s*])?)\*');
final _lines = RegExp(
  r'(?<![\p{L}\p{N}_])_([^\s_](?:[^_]*[^\s_])?)_(?![\p{L}\p{N}_])',
  unicode: true,
);
final _unclosed = RegExp(r'(^|\s)[*_]([^\s*_])');
final _spaces = RegExp(r'\s+');
final _said = RegExp(r'[\p{L}\p{N}]', unicode: true);

String _unmarked(String line) => line
    .replaceAll(_breaks, ' ')
    .replaceAllMapped(_links, (m) => m[1]!)
    .replaceAll(_marks, '')
    .replaceAll(_leads, '')
    .replaceAll(_runs, '')
    .replaceAllMapped(_stars, (m) => m[1]!)
    .replaceAllMapped(_lines, (m) => m[1]!)
    .replaceAllMapped(_unclosed, (m) => '${m[1]}${m[2]}')
    .replaceAll(_spaces, ' ')
    .trim();

String? plainLine(String? words) {
  final line = words?.trim() ?? '';
  if (line.startsWith('```') ||
      line.startsWith('~~~') ||
      !line.contains(_said)) {
    return null;
  }
  final plain = line.startsWith('|')
      ? line
            .split('|')
            .map(_unmarked)
            .where((c) => c.contains(_said))
            .join(', ')
      : _unmarked(line);
  return plain.isEmpty ? null : plain;
}
