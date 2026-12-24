import 'answer_table.dart';

final _dots = RegExp(r'^[ \t]*• +', multiLine: true);

String listed(String words) => words.replaceAll(_dots, '- ');

final _halfMark = RegExp(r'\s*\[[\d,\s]*$');
final _halfLink = RegExp(
  r'\[([^\[\]]*)\]\([^)\s]*$|\[([^\[\]\d][^\[\]]*)$|\[([^\[\]\d][^\[\]]+)\]$',
);
final _bareLine = RegExp(r'^\s*(?:[-*+>#=_~`|]+|\d{1,3}[.)]?)\s*$');

String settledMarks(String arriving) {
  var text = settledAnswer(arriving);
  final fences = '```'.allMatches(text).length;
  if (fences.isOdd) return text;
  final cut = text.lastIndexOf('\n') + 1;
  if (_bareLine.hasMatch(text.substring(cut))) {
    text = text.substring(0, cut);
  }
  text = text.replaceFirst(_halfMark, '');
  text = text.replaceFirstMapped(_halfLink, (m) => m[1] ?? m[2] ?? m[3] ?? '');
  final block = text.lastIndexOf('\n\n') + 1;
  return text.substring(0, block) + _closed(text.substring(block));
}

final _runs = RegExp(r'`+|\*+');
final _space = RegExp(r'\s');

String _closed(String words) {
  final open = <({String mark, int at})>[];
  for (final run in _runs.allMatches(words)) {
    final mark = run[0]!;
    final inCode = open.lastOrNull?.mark == '`';
    if (mark.startsWith('`')) {
      inCode ? open.removeLast() : open.add((mark: '`', at: run.start));
      continue;
    }
    if (inCode) continue;
    final spaced = run.start == 0 || _space.hasMatch(words[run.start - 1]);
    final ends = run.end == words.length;
    final top = open.lastOrNull;
    if (top != null && !spaced) {
      if (ends && mark.length < top.mark.length) {
        return _closed(words.substring(0, run.start));
      }
      open.removeLast();
    } else if (ends) {
      return _closed(words.substring(0, run.start));
    } else if (!_space.hasMatch(words[run.end])) {
      open.add((mark: mark, at: run.start));
    }
  }
  var out = words;
  for (final (:mark, :at) in open.reversed) {
    final inside = out.substring(at + mark.length);
    out = inside.trim().isEmpty
        ? out.substring(0, at)
        : '${out.trimRight()}$mark';
  }
  return out;
}

const _above = {
  '0': '⁰',
  '1': '¹',
  '2': '²',
  '3': '³',
  '4': '⁴',
  '5': '⁵',
  '6': '⁶',
  '7': '⁷',
  '8': '⁸',
  '9': '⁹',
  '-': '⁻',
  '+': '⁺',
  'n': 'ⁿ',
};
const _signs = {
  r'\times': '×',
  r'\cdot': '·',
  r'\div': '÷',
  r'\pm': '±',
  r'\leq': '≤',
  r'\geq': '≥',
  r'\neq': '≠',
  r'\approx': '≈',
  r'\infty': '∞',
  r'\pi': 'π',
  r'\Delta': 'Δ',
  r'\sum': '∑',
  r'\rightarrow': '→',
  r'\to': '→',
  r'\left': '',
  r'\right': '',
  r'\,': ' ',
};

String plainMaths(String source) {
  var text = source.trim();
  final fraction = RegExp(r'\\[dt]?frac\{([^{}]*)\}\{([^{}]*)\}');
  while (fraction.hasMatch(text)) {
    text = text.replaceAllMapped(fraction, (m) {
      String side(String part) =>
          part.trim().contains(RegExp(r'[\s+\-]')) ? '($part)' : part;
      return '${side(m[1]!)} / ${side(m[2]!)}';
    });
  }
  text = text.replaceAllMapped(
    RegExp(r'\\(?:text|mathrm|mathbf)\{([^{}]*)\}'),
    (m) => m[1]!,
  );
  text = text.replaceAllMapped(RegExp(r'\\sqrt\{([^{}]*)\}'), (m) {
    return '√(${m[1]})';
  });
  text = text.replaceAllMapped(RegExp(r'\^(?:\{([^{}]*)\}|(.))'), (m) {
    final raised = m[1] ?? m[2]!;
    final signs = raised.split('').map((c) => _above[c]);
    return signs.every((c) => c != null) ? signs.join() : '^($raised)';
  });
  for (final MapEntry(:key, :value) in _signs.entries) {
    text = text.replaceAll(key, value);
  }
  return text.replaceAll(RegExp(r' {2,}'), ' ').trim();
}

const mathsFence = 'maths';

String readableMaths(String source) {
  if (!source.contains(r'\(') &&
      !source.contains(r'\[') &&
      !source.contains(r'$$')) {
    return source;
  }
  return source
      .replaceAllMapped(
        RegExp(r'\\\[([\s\S]+?)\\\]|\$\$([\s\S]+?)\$\$'),
        (m) => '\n\n```$mathsFence\n${plainMaths(m[1] ?? m[2]!)}\n```\n\n',
      )
      .replaceAllMapped(
        RegExp(r'\\\((.+?)\\\)'),
        (m) => plainMaths(m[1]!).replaceAll(' ', '\u00a0'),
      );
}

String typeset(String words, {String? before}) {
  final out = StringBuffer();
  final chars = words.split('');
  for (final (i, char) in chars.indexed) {
    final last = i > 0 ? chars[i - 1] : before;
    final opens = last == null || RegExp(r'[\s(\[{—–“‘]').hasMatch(last);
    switch (char) {
      case '"':
        out.write(opens ? '“' : '”');
      case "'":
        final next = i + 1 < chars.length ? chars[i + 1] : '';
        out.write(opens && !RegExp(r'\d').hasMatch(next) ? '‘' : '’');
      default:
        out.write(char);
    }
  }
  return out
      .toString()
      .replaceAll('...', '…')
      .replaceAll(RegExp(r'\s+--\s+'), ' – ')
      .replaceAll('--', '—')
      .replaceAllMapped(
        RegExp(r'(?<![\d-])(\d{1,4})-(\d{1,4})(?![\d-])'),
        (m) => '${m[1]}–${m[2]}',
      )
      .replaceAllMapped(
        RegExp(r'\b([Cc]hapters?|[Cc]apítulos?|page|pages|página) (?=\d)'),
        (m) => '${m[1]}\u00a0',
      );
}

String unwidowed(String heading) {
  final at = heading.trimRight().lastIndexOf(' ');
  if (at <= 0 || heading.length - at > 14 || heading.length < 24) {
    return heading;
  }
  return heading.replaceRange(at, at + 1, '\u00a0');
}
