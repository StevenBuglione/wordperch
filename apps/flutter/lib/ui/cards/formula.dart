import 'dart:math' as math;

sealed class Term {
  const Term();
  double at(Map<String, double> known);
}

class Amount extends Term {
  const Amount(this.value);
  final double value;
  @override
  double at(Map<String, double> known) => value;
}

class Name extends Term {
  const Name(this.id);
  final String id;
  @override
  double at(Map<String, double> known) =>
      known[id] ??
      switch (id) {
        'pi' => math.pi,
        'e' => math.e,
        _ => double.nan,
      };
}

class Pair extends Term {
  const Pair(this.sign, this.a, this.b);
  final String sign;
  final Term a, b;
  @override
  double at(Map<String, double> known) {
    final x = a.at(known), y = b.at(known);
    return switch (sign) {
      '+' => x + y,
      '-' => x - y,
      '*' => x * y,
      '/' => x / y,
      _ => math.pow(x, y).toDouble(),
    };
  }
}

class Minus extends Term {
  const Minus(this.a);
  final Term a;
  @override
  double at(Map<String, double> known) => -a.at(known);
}

class Apply extends Term {
  const Apply(this.name, this.a);
  final String name;
  final Term a;
  static const names = {'sqrt', 'sin', 'cos', 'exp', 'log'};
  @override
  double at(Map<String, double> known) {
    final x = a.at(known);
    return switch (name) {
      'sqrt' => math.sqrt(x),
      'sin' => math.sin(x),
      'cos' => math.cos(x),
      'exp' => math.exp(x),
      _ => math.log(x),
    };
  }
}

Term? readFormula(String text) {
  if (text.isEmpty || text.length > 240) return null;
  final parts = _split(text);
  if (parts == null) return null;
  final reader = _Reader(parts);
  final term = reader.sum(0);
  return reader.at == parts.length ? term : null;
}

List<String>? _split(String text) {
  final plain = text
      .replaceAll('−', '-')
      .replaceAll('×', '*')
      .replaceAll('·', '*')
      .replaceAll('÷', '/');
  final rule = RegExp(r'\s*(\d+(?:\.\d+)?|\.\d+|[A-Za-z_]\w*|[-+*/^()])');
  final parts = <String>[];
  var at = 0;
  final end = plain.trimRight().length;
  while (at < end) {
    final m = rule.matchAsPrefix(plain, at);
    if (m == null) return null;
    parts.add(m[1]!);
    at = m.end;
  }
  return parts;
}

class _Reader {
  _Reader(this.parts);
  final List<String> parts;
  int at = 0;

  String? get next => parts.elementAtOrNull(at);

  Term? _chain(Term? Function(int) step, Set<String> signs, int deep) {
    var a = step(deep + 1);
    while (a != null && signs.contains(next)) {
      final sign = parts[at++];
      final b = step(deep + 1);
      a = b == null ? null : Pair(sign, a, b);
    }
    return a;
  }

  Term? sum(int deep) =>
      deep > 90 ? null : _chain(product, const {'+', '-'}, deep);

  Term? product(int deep) => _chain(signed, const {'*', '/'}, deep);

  Term? signed(int deep) {
    if (deep > 90) return null;
    if (next != '-') return power(deep);
    at++;
    final a = signed(deep + 1);
    return a == null ? null : Minus(a);
  }

  Term? power(int deep) {
    final a = one(deep);
    if (a == null || next != '^') return a;
    at++;
    final b = signed(deep + 1);
    return b == null ? null : Pair('^', a, b);
  }

  Term? one(int deep) {
    final part = next;
    if (part == null || deep > 90) return null;
    at++;
    if (part == '(') {
      final a = sum(deep + 1);
      if (next != ')') return null;
      at++;
      return a;
    }
    final value = double.tryParse(part);
    if (value != null) return Amount(value);
    if (!RegExp(r'^[A-Za-z_]').hasMatch(part)) return null;
    if (next != '(') return Name(part);
    if (!Apply.names.contains(part)) return null;
    at++;
    final a = sum(deep + 1);
    if (a == null || next != ')') return null;
    at++;
    return Apply(part, a);
  }
}
