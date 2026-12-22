import 'dart:ui';

final _token = RegExp('[A-Za-z]|-?[0-9]*[.]?[0-9]+');
const _needs = {
  'M': 2,
  'L': 2,
  'H': 1,
  'V': 1,
  'Q': 4,
  'C': 6,
  'O': 3,
  'E': 4,
  'R': 5,
  'Z': 0,
};
final _shapes = <String, Path>{};

Path shape(String words) => _shapes[words] ??= _read(words);

Path _read(String words) {
  final path = Path();
  final parts = [for (final m in _token.allMatches(words)) m.group(0)!];
  var i = 0, x = 0.0, y = 0.0;
  var order = '';
  while (i < parts.length) {
    if (_needs.containsKey(parts[i])) order = parts[i++];
    final need = _needs[order];
    if (need == null || i + need > parts.length) return path;
    final n = <double>[];
    for (var k = 0; k < need; k++) {
      final value = double.tryParse(parts[i + k]);
      if (value == null) return path;
      n.add(value.clamp(-400, 400));
    }
    i += need;
    switch (order) {
      case 'M':
        path.moveTo(x = n[0], y = n[1]);
        order = 'L';
      case 'L':
        path.lineTo(x = n[0], y = n[1]);
      case 'H':
        path.lineTo(x = n[0], y);
      case 'V':
        path.lineTo(x, y = n[0]);
      case 'Q':
        path.quadraticBezierTo(n[0], n[1], x = n[2], y = n[3]);
      case 'C':
        path.cubicTo(n[0], n[1], n[2], n[3], x = n[4], y = n[5]);
      case 'O':
        path.addOval(Rect.fromCircle(center: Offset(n[0], n[1]), radius: n[2]));
      case 'E':
        path.addOval(
          Rect.fromCenter(
            center: Offset(n[0], n[1]),
            width: n[2] * 2,
            height: n[3] * 2,
          ),
        );
      case 'R':
        path.addRRect(
          RRect.fromRectAndRadius(
            Rect.fromLTWH(n[0], n[1], n[2], n[3]),
            Radius.circular(n[4]),
          ),
        );
      case 'Z':
        path.close();
        order = '';
    }
  }
  return path;
}
