enum ArrivalStage {
  waiting,
  sending,
  paused,
  needsFile,
  checking,
  added,
  alreadyThere,
  failed,
}

enum ArrivalProblem {
  unsupported,
  protected,
  damaged,
  empty,
  chapterTooLong,
  changed,
  noSpace,
  server,
  tooLarge,
  notAllowed,
}

enum FitKind { author, series, edition }

class FitChange {
  const FitChange(this.kind, this.name, {this.id, this.number});
  final FitKind kind;
  final String name;
  final String? id;
  final num? number;

  @override
  bool operator ==(Object other) =>
      other is FitChange &&
      other.kind == kind &&
      other.name == name &&
      other.id == id &&
      other.number == number;

  @override
  int get hashCode => Object.hash(kind, name, id, number);
}

class ArrivalFit {
  const ArrivalFit(this.changes, {this.undo = false});
  final List<FitChange> changes;
  final bool undo;

  FitChange? get told => [
    for (final kind in const [FitKind.edition, FitKind.series, FitKind.author])
      ...changes.where((change) => change.kind == kind),
  ].firstOrNull;

  @override
  bool operator ==(Object other) =>
      other is ArrivalFit &&
      other.undo == undo &&
      other.changes.length == changes.length &&
      changes.indexed.every((one) => other.changes[one.$1] == one.$2);

  @override
  int get hashCode => Object.hash(undo, Object.hashAll(changes));
}

enum BookIdentity { looking, certain, asking, unknown }

class BookLookup {
  const BookLookup(
    this.identity, {
    this.filling = false,
    this.silent = const [],
    this.unreached = false,
  });
  final BookIdentity identity;
  final bool filling, unreached;
  final List<String> silent;

  bool get working => identity == BookIdentity.looking || filling;

  @override
  bool operator ==(Object other) =>
      other is BookLookup &&
      other.identity == identity &&
      other.filling == filling &&
      other.unreached == unreached &&
      other.silent.join('\n') == silent.join('\n');

  @override
  int get hashCode =>
      Object.hash(identity, filling, unreached, silent.join('\n'));
}

enum LookupClosed { keptFromAi, unsaid }

class NewBook {
  const NewBook({
    required this.id,
    required this.title,
    this.authors = const [],
    this.format = '',
    this.cover = false,
  });
  final String id, title, format;
  final List<String> authors;
  final bool cover;

  String get author => authors.join(', ');

  @override
  bool operator ==(Object other) =>
      other is NewBook &&
      other.id == id &&
      other.title == title &&
      other.author == author &&
      other.format == format &&
      other.cover == cover;

  @override
  int get hashCode => Object.hash(id, title, author, format, cover);
}

enum QuestionAbout { book, series, author, record }

class BookChoice {
  const BookChoice(
    this.id,
    this.name, {
    this.authors = const [],
    this.books,
    this.number,
    this.cover,
    this.source,
    this.published,
  });
  final String id, name;
  final List<String> authors;
  final int? books;
  final num? number;
  final String? cover, source, published;

  String get author => authors.join(', ');
  String get year => published == null
      ? ''
      : RegExp(r'\d{4}').firstMatch(published!)?[0] ?? published!;
}

class BookQuestion {
  const BookQuestion(this.id, this.about, this.choices, {this.subject});
  final String id;
  final String? subject;
  final QuestionAbout about;
  final List<BookChoice> choices;

  bool get single => choices.length == 1;
  bool twice(BookChoice choice) => choices.any(
    (other) => other.id != choice.id && other.name == choice.name,
  );
}

class Arrival {
  const Arrival({
    required this.key,
    required this.file,
    required this.bytes,
    this.id,
    this.sent = 0,
    this.stage = ArrivalStage.waiting,
    this.problem,
    this.retry = false,
    this.everyone = false,
    this.mayShare = false,
    this.addedAt = 0,
    this.book,
    this.fit,
    this.question,
    this.lookup,
    this.closed,
    this.offersAi = false,
  });
  final String key, file;
  final String? id;
  final int bytes, sent, addedAt;
  final ArrivalStage stage;
  final ArrivalProblem? problem;
  final bool retry, everyone, mayShare, offersAi;
  final NewBook? book;
  final ArrivalFit? fit;
  final BookQuestion? question;
  final BookLookup? lookup;
  final LookupClosed? closed;

  String get name => file.replaceFirst(RegExp(r'\.[A-Za-z0-9]{2,4}$'), '');
  bool get readable =>
      book != null &&
      (stage == ArrivalStage.added || stage == ArrivalStage.alreadyThere);
  bool get moving => switch (stage) {
    ArrivalStage.waiting || ArrivalStage.sending || ArrivalStage.paused => true,
    _ => false,
  };
  bool get unfinished =>
      moving ||
      stage == ArrivalStage.needsFile ||
      stage == ArrivalStage.checking;
  bool get stoppable => moving || stage == ArrivalStage.needsFile;
  bool get asks => stage == ArrivalStage.added && question != null;
  String get subject => switch (question) {
    BookQuestion(:final subject?) => subject,
    BookQuestion(about: QuestionAbout.author) => book?.author ?? name,
    _ => book?.title ?? name,
  };
  bool get looking => stage == ArrivalStage.added && lookup?.working == true;
  bool get failed => stage == ArrivalStage.failed;
  bool get private => stage == ArrivalStage.added && !everyone;
  double get part => bytes <= 0 ? 0 : (sent / bytes).clamp(0, 1).toDouble();
  ArrivalKey get place => ArrivalKey.parse(key);

  Arrival at(ArrivalStage stage) => _copy(stage: stage);

  Arrival refused(ArrivalProblem problem, {bool retry = false}) =>
      _copy(stage: ArrivalStage.failed, problem: problem, retry: retry);

  Arrival again(String key) => Arrival(key: key, file: file, bytes: bytes);

  Arrival _copy({
    required ArrivalStage stage,
    ArrivalProblem? problem,
    bool? retry,
  }) => Arrival(
    key: key,
    file: file,
    bytes: bytes,
    id: id,
    sent: sent,
    stage: stage,
    problem: problem ?? this.problem,
    retry: retry ?? this.retry,
    everyone: everyone,
    mayShare: mayShare,
    addedAt: addedAt,
    book: book,
    fit: fit,
    question: question,
    lookup: lookup,
    closed: closed,
    offersAi: offersAi,
  );
}

class ArrivalKey {
  const ArrivalKey(this.group, this.index, [this.attempt = 0]);

  factory ArrivalKey.parse(String key) {
    final match = _form.firstMatch(key);
    if (match == null) return ArrivalKey(key, 0);
    return ArrivalKey(match[1]!, int.parse(match[2]!), int.parse(match[3]!));
  }

  static final _form = RegExp(r'^(wp-[a-z0-9]{8,40})-(\d{1,5})-(\d{1,3})$');
  final String group;
  final int index, attempt;

  ArrivalKey get next => ArrivalKey(group, index, attempt + 1);

  @override
  String toString() => '$group-$index-$attempt';
}

class ArrivalGroup {
  const ArrivalGroup(this.id, this.items);
  final String id;
  final List<Arrival> items;

  static List<ArrivalGroup> of(Iterable<Arrival> arrivals) {
    final groups = <String, List<Arrival>>{};
    for (final arrival in arrivals) {
      (groups[arrival.place.group] ??= []).add(arrival);
    }
    return [
      for (final MapEntry(:key, :value) in groups.entries)
        ArrivalGroup(
          key,
          value..sort((a, b) => a.place.index.compareTo(b.place.index)),
        ),
    ];
  }

  bool get single => items.length == 1;
  bool get done => !items.any((item) => item.unfinished);
  bool get stoppable => items.any((item) => item.stoppable);
  int get shelved => items.where((item) => item.readable).length;
  List<Arrival> get asking => [...items.where((item) => item.asks)];
  int get offersAi => items.where((item) => item.offersAi).length;
  List<Arrival> get refused => [...items.where((item) => item.failed)];
  List<Arrival> get stopped => [
    ...items.where((item) => item.stage == ArrivalStage.needsFile),
  ];
  bool get settled => done && asking.isEmpty && refused.isEmpty;
}

class AddingLimits {
  const AddingLimits({
    this.bytes = 512 * 1024 * 1024,
    this.part = 8 * 1024 * 1024,
    this.formats = const ['epub', 'fb2', 'pdf', 'cbz', 'cbr', 'cb7'],
  });
  final int bytes, part;
  final List<String> formats;

  ArrivalProblem? refuses(String name, int size) {
    final dot = name.lastIndexOf('.');
    if (dot < 1 || !formats.contains(name.substring(dot + 1).toLowerCase())) {
      return ArrivalProblem.unsupported;
    }
    if (size <= 0) return ArrivalProblem.empty;
    return size > bytes ? ArrivalProblem.tooLarge : null;
  }
}

String megabytes(int bytes) {
  final size = bytes / (1024 * 1024);
  if (size >= 9.95) return '${size.round()}';
  final short = size.toStringAsFixed(1);
  return short == '0.0' && bytes > 0 ? '0.1' : short;
}

String volume(num number) =>
    number == number.roundToDouble() ? '${number.round()}' : '$number';
