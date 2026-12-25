import 'arrival.dart' show volume;

enum FactOrigin { file, person, library, source, connection }

class BookFact {
  const BookFact(
    this.field,
    this.value, {
    this.origin = FactOrigin.file,
    this.source,
    this.link,
    this.yours = false,
    this.editable = false,
  });
  final String field;
  final Object? value;
  final FactOrigin origin;
  final String? source;
  final Uri? link;
  final bool yours, editable;

  String get words => factWords(value);
  bool get blank => words.trim().isEmpty;
}

class BookFacts {
  const BookFacts(this.fields, {this.identifiers = const [], this.library});
  final String? library;
  final List<BookFact> fields, identifiers;

  BookFact? of(String field) =>
      fields.where((fact) => fact.field == field).firstOrNull;
  List<BookFact> get numbers => [
    for (final fact in identifiers)
      if (const {'isbn', 'doi'}.contains(fact.field)) fact,
  ];
  bool saidAlready(BookFact fact) =>
      fact.field == 'firstPublished' &&
      (of('date')?.words.startsWith(fact.words) ?? false);
  List<BookFact> get changed => [
    ...fields.where(
      (fact) => fact.origin == FactOrigin.person && fact.editable,
    ),
  ];
  Map<String, Uri> get pages {
    final all = <String, Uri>{};
    for (final fact in [...fields, ...identifiers]) {
      if ((fact.source, fact.link) case (final name?, final link?)) {
        all.putIfAbsent(name, () => link);
      }
    }
    return all;
  }

  bool get found => [
    ...fields,
    ...identifiers,
  ].any((fact) => fact.origin == FactOrigin.source);
  bool get editable => fields.any((fact) => fact.editable);
}

String factWords(Object? value, [String between = ', ']) => switch (value) {
  null => '',
  final num number => volume(number),
  final List<Object?> all => all.map(factWords).join(between),
  _ => '$value',
};

Object? factValue(String field, String typed) {
  final words = typed.trim();
  if (words.isEmpty) return null;
  return switch (field) {
    'authors' => [
      for (final line in words.split('\n'))
        if (line.trim().isNotEmpty) line.trim(),
    ],
    'number' => num.tryParse(words.replaceFirst(',', '.')) ?? words,
    _ => words,
  };
}
