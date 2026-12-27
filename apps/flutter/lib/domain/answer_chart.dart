typedef ChartRow = ({String label, String value, double amount});

final _bars = RegExp(r'[\u2580-\u259F\u25A0\u25AC]+');
final _drawn = RegExp(
  r'^(.*?\S)[\s|:]*[\u2580-\u259F\u25A0\u25AC]+[\s|:]*(\d[\d,.]*)(\s*%)?$',
);
final _written = RegExp(r'^(.*?\S)\s*[:|]\s*(\d[\d,.]*)(\s*%)?$');

final _decimalComma = RegExp(r'^(\d+|\d{1,3}(?:\.\d{3})+),(\d{1,2}|\d{4,})$');
final _dotted = RegExp(r'^\d{1,3}(\.\d{3}){2,}$');

double? _amount(String written) => double.tryParse(switch (written) {
  _ when _decimalComma.hasMatch(written) =>
    written.replaceAll('.', '').replaceAll(',', '.'),
  _ when _dotted.hasMatch(written) => written.replaceAll('.', ''),
  _ => written.replaceAll(',', ''),
});

List<ChartRow>? chartRows(String code, {bool named = false}) {
  final lines = [
    for (final line in code.split('\n'))
      if (line.trim().isNotEmpty) line.trim(),
  ];
  if (lines.length < 2 || !named && !lines.every(_bars.hasMatch)) return null;
  final rows = <ChartRow>[];
  for (final line in lines) {
    final found = _drawn.firstMatch(line) ?? _written.firstMatch(line);
    final value = found?.group(2);
    final amount = _amount(value ?? '');
    if (found == null || value == null || amount == null) return null;
    rows.add((
      label: found.group(1)!,
      value: '$value${found.group(3) ?? ''}'.replaceAll(' ', '\u00a0'),
      amount: amount,
    ));
  }
  return rows;
}
