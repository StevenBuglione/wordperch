typedef Fields = Map<Object?, Object?>;

extension ReadFields on Fields {
  String text(String key, [String fallback = '']) => switch (this[key]) {
    final String s => s,
    final num n => '$n',
    _ => fallback,
  };
  double number(String key, [double fallback = 0]) => switch (this[key]) {
    final num n => n.toDouble(),
    _ => fallback,
  };
  int whole(String key, [int fallback = 0]) =>
      number(key, fallback.toDouble()).round();
  bool flag(String key) => this[key] == true;
  List<Fields> rows(String key) => rowsOf(this[key]);
  List<String> words(String key) => switch (this[key]) {
    final List<Object?> l => l.whereType<String>().toList(),
    _ => const [],
  };
}

List<Fields> rowsOf(Object? value) => switch (value) {
  final List<Object?> l => l.whereType<Fields>().toList(),
  _ => const [],
};

class Person {
  Person(Fields f)
    : id = f.text('id'),
      name = f.text('name'),
      short = f.text('short', f.text('name').split(' ').first),
      role = f.text('role'),
      since = f.whole('since', 1),
      gone = f.whole('gone', 999),
      dark = f.flag('dark');
  final String id, name, short, role;
  final int since, gone;
  final bool dark;
}

enum BondKind {
  love(0xffff8fb1),
  trust(0xff9fc4ff),
  care(0xff8fe0b5),
  danger(0xffff5a4d);

  const BondKind(this.color);
  final int color;
  static BondKind named(String name) =>
      values.where((k) => k.name == name).firstOrNull ?? trust;
}

class Bond {
  Bond(Fields f)
    : from = f.text('from'),
      to = f.text('to'),
      label = f.text('label'),
      since = f.whole('since', 1),
      kind = BondKind.named(f.text('kind'));
  final String from, to, label;
  final int since;
  final BondKind kind;
  bool touches(String id) => from == id || to == id;
  String other(String id) => from == id ? to : from;
}

class Stop {
  Stop(Fields f)
    : name = f.text('name'),
      note = f.text('note'),
      lat = f.number('lat'),
      lon = f.number('lon'),
      chapter = f.whole('chapter', 1),
      hidden = f.flag('via'),
      left = f.flag('left'),
      sea = f.flag('sea');
  final String name, note;
  final double lat, lon;
  final int chapter;
  final bool hidden, left, sea;
}

class Beat {
  Beat(Fields f)
    : chapter = f.whole('chapter', 1),
      level = f.number('level'),
      title = f.text('title'),
      note = f.text('note');
  final int chapter;
  final double level;
  final String title, note;
}
