library;

import '../api.dart' show Json;

double _number(Object? value) => (value as num).toDouble();

final class AcceptSuggestions {
  const AcceptSuggestions({required this.operation, required this.ids});

  factory AcceptSuggestions.fromJson(Json json) => AcceptSuggestions(
    operation: switch (json['operation']) {
      final v? => v as String,
      _ => throw const FormatException('operation'),
    },
    ids: switch (json['ids']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('ids'),
    },
  );

  final String operation;
  final List<String> ids;

  Json toJson() => {'operation': operation, 'ids': ids};
}

final class AccountEnrollment {
  const AccountEnrollment({
    required this.username,
    required this.password,
    required this.invitation,
  });

  factory AccountEnrollment.fromJson(Json json) => AccountEnrollment(
    username: switch (json['username']) {
      final v? => v as String,
      _ => throw const FormatException('username'),
    },
    password: switch (json['password']) {
      final v? => v as String,
      _ => throw const FormatException('password'),
    },
    invitation: switch (json['invitation']) {
      final v? => v as String,
      _ => throw const FormatException('invitation'),
    },
  );

  final String username;
  final String password;
  final String invitation;

  Json toJson() => {
    'username': username,
    'password': password,
    'invitation': invitation,
  };
}

final class AccountFinish {
  const AccountFinish({required this.username, required this.password});

  factory AccountFinish.fromJson(Json json) => AccountFinish(
    username: switch (json['username']) {
      final v? => v as String,
      _ => throw const FormatException('username'),
    },
    password: switch (json['password']) {
      final v? => v as String,
      _ => throw const FormatException('password'),
    },
  );

  final String username;
  final String password;

  Json toJson() => {'username': username, 'password': password};
}

final class AccountInvitationRequest {
  const AccountInvitationRequest({this.username, this.readerId});

  factory AccountInvitationRequest.fromJson(Json json) =>
      AccountInvitationRequest(
        username: switch (json['username']) {
          null => null,
          final v => v as String,
        },
        readerId: switch (json['readerId']) {
          null => null,
          final v => v as String,
        },
      );

  final String? username;
  final String? readerId;

  Json toJson() => {
    if (username != null) 'username': username!,
    if (readerId != null) 'readerId': readerId!,
  };
}

final class AccountLogin {
  const AccountLogin({required this.username, required this.password});

  factory AccountLogin.fromJson(Json json) => AccountLogin(
    username: switch (json['username']) {
      final v? => v as String,
      _ => throw const FormatException('username'),
    },
    password: switch (json['password']) {
      final v? => v as String,
      _ => throw const FormatException('password'),
    },
  );

  final String username;
  final String password;

  Json toJson() => {'username': username, 'password': password};
}

final class AccountRecovery {
  const AccountRecovery({
    required this.username,
    required this.password,
    required this.recoveryCode,
  });

  factory AccountRecovery.fromJson(Json json) => AccountRecovery(
    username: switch (json['username']) {
      final v? => v as String,
      _ => throw const FormatException('username'),
    },
    password: switch (json['password']) {
      final v? => v as String,
      _ => throw const FormatException('password'),
    },
    recoveryCode: switch (json['recoveryCode']) {
      final v? => v as String,
      _ => throw const FormatException('recoveryCode'),
    },
  );

  final String username;
  final String password;
  final String recoveryCode;

  Json toJson() => {
    'username': username,
    'password': password,
    'recoveryCode': recoveryCode,
  };
}

final class AccountRecoveryCode {
  const AccountRecoveryCode({required this.recoveryCode});

  factory AccountRecoveryCode.fromJson(Json json) => AccountRecoveryCode(
    recoveryCode: switch (json['recoveryCode']) {
      final v? => v as String,
      _ => throw const FormatException('recoveryCode'),
    },
  );

  final String recoveryCode;

  Json toJson() => {'recoveryCode': recoveryCode};
}

final class AddedBook {
  const AddedBook({
    required this.id,
    required this.key,
    required this.name_,
    required this.bytes,
    required this.received,
    required this.state,
    this.reason,
    this.retry,
    required this.audience,
    required this.mayShare,
    required this.addedAt,
    this.book,
    this.fitted,
    this.question,
    this.lookup,
    this.notLookedUp,
  });

  factory AddedBook.fromJson(Json json) => AddedBook(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    key: switch (json['key']) {
      final v? => v as String,
      _ => throw const FormatException('key'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    bytes: switch (json['bytes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('bytes'),
    },
    received: switch (json['received']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('received'),
    },
    state: switch (json['state']) {
      final v? => AddedBookState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    reason: switch (json['reason']) {
      null => null,
      final v => AddedBookReason.fromJson(v),
    },
    retry: switch (json['retry']) {
      null => null,
      final v => v as bool,
    },
    audience: switch (json['audience']) {
      final v? => AddedBookAudience.fromJson(v),
      _ => throw const FormatException('audience'),
    },
    mayShare: switch (json['mayShare']) {
      final v? => v as bool,
      _ => throw const FormatException('mayShare'),
    },
    addedAt: switch (json['addedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('addedAt'),
    },
    book: switch (json['book']) {
      null => null,
      final v => AddedBookFound.fromJson(v as Json),
    },
    fitted: switch (json['fitted']) {
      null => null,
      final v => AddedBookFitted.fromJson(v as Json),
    },
    question: switch (json['question']) {
      null => null,
      final v => AddedBookQuestion.fromJson(v as Json),
    },
    lookup: switch (json['lookup']) {
      null => null,
      final v => AddedBookLookup.fromJson(v as Json),
    },
    notLookedUp: switch (json['notLookedUp']) {
      null => null,
      final v => AddedBookNotLookedUp.fromJson(v),
    },
  );

  final String id;
  final String key;
  final String name_;
  final int bytes;
  final int received;
  final AddedBookState state;
  final AddedBookReason? reason;
  final bool? retry;
  final AddedBookAudience audience;
  final bool mayShare;
  final int addedAt;
  final AddedBookFound? book;
  final AddedBookFitted? fitted;
  final AddedBookQuestion? question;
  final AddedBookLookup? lookup;
  final AddedBookNotLookedUp? notLookedUp;

  Json toJson() => {
    'id': id,
    'key': key,
    'name': name_,
    'bytes': bytes,
    'received': received,
    'state': state.toJson(),
    if (reason != null) 'reason': reason!.toJson(),
    if (retry != null) 'retry': retry!,
    'audience': audience.toJson(),
    'mayShare': mayShare,
    'addedAt': addedAt,
    if (book != null) 'book': book!.toJson(),
    if (fitted != null) 'fitted': fitted!.toJson(),
    if (question != null) 'question': question!.toJson(),
    if (lookup != null) 'lookup': lookup!.toJson(),
    if (notLookedUp != null) 'notLookedUp': notLookedUp!.toJson(),
  };
}

enum AddedBookAbout {
  book('book'),
  series('series'),
  author('author'),
  record('record');

  const AddedBookAbout(this.wire);
  final String wire;

  static AddedBookAbout fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AddedBookAbout: $value'),
  );

  String toJson() => wire;
}

final class AddedBookAnswer {
  const AddedBookAnswer({required this.question, this.candidate, this.chosen});

  factory AddedBookAnswer.fromJson(Json json) => AddedBookAnswer(
    question: switch (json['question']) {
      final v? => v as String,
      _ => throw const FormatException('question'),
    },
    candidate: switch (json['candidate']) {
      null => null,
      final v => v as String,
    },
    chosen: switch (json['chosen']) {
      null => null,
      final v => v as String,
    },
  );

  final String question;
  final String? candidate;
  final String? chosen;

  Json toJson() => {
    'question': question,
    if (candidate != null) 'candidate': candidate!,
    if (chosen != null) 'chosen': chosen!,
  };
}

enum AddedBookAudience {
  everyone('everyone'),
  private('private');

  const AddedBookAudience(this.wire);
  final String wire;

  static AddedBookAudience fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AddedBookAudience: $value'),
  );

  String toJson() => wire;
}

final class AddedBookAudienceInput {
  const AddedBookAudienceInput({required this.audience});

  factory AddedBookAudienceInput.fromJson(Json json) => AddedBookAudienceInput(
    audience: switch (json['audience']) {
      final v? => AddedBookAudience.fromJson(v),
      _ => throw const FormatException('audience'),
    },
  );

  final AddedBookAudience audience;

  Json toJson() => {'audience': audience.toJson()};
}

final class AddedBookCandidate {
  const AddedBookCandidate({
    required this.id,
    required this.name_,
    required this.authors,
    this.books,
    this.number,
    this.cover,
    this.library,
    this.source,
    this.published,
    required this.why,
  });

  factory AddedBookCandidate.fromJson(Json json) => AddedBookCandidate(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    authors: switch (json['authors']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('authors'),
    },
    books: switch (json['books']) {
      null => null,
      final v => (v as num).toInt(),
    },
    number: switch (json['number']) {
      null => null,
      final v => _number(v),
    },
    cover: switch (json['cover']) {
      null => null,
      final v => v as String,
    },
    library: switch (json['library']) {
      null => null,
      final v => v as String,
    },
    source: switch (json['source']) {
      null => null,
      final v => v as String,
    },
    published: switch (json['published']) {
      null => null,
      final v => v as String,
    },
    why: switch (json['why']) {
      final v? => [for (final e in v as List) AddedBookWhy.fromJson(e)],
      _ => throw const FormatException('why'),
    },
  );

  final String id;
  final String name_;
  final List<String> authors;
  final int? books;
  final double? number;
  final String? cover;
  final String? library;
  final String? source;
  final String? published;
  final List<AddedBookWhy> why;

  Json toJson() => {
    'id': id,
    'name': name_,
    'authors': authors,
    if (books != null) 'books': books!,
    if (number != null) 'number': number!,
    if (cover != null) 'cover': cover!,
    if (library != null) 'library': library!,
    if (source != null) 'source': source!,
    if (published != null) 'published': published!,
    'why': [for (final e in why) e.toJson()],
  };
}

final class AddedBookChange {
  const AddedBookChange({
    required this.kind,
    this.from,
    this.to,
    this.series,
    this.number,
    this.of,
    this.library,
  });

  factory AddedBookChange.fromJson(Json json) => AddedBookChange(
    kind: switch (json['kind']) {
      final v? => AddedBookChangeKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    from: switch (json['from']) {
      null => null,
      final v => v as String,
    },
    to: switch (json['to']) {
      null => null,
      final v => v as String,
    },
    series: switch (json['series']) {
      null => null,
      final v => AddedBookPlace.fromJson(v as Json),
    },
    number: switch (json['number']) {
      null => null,
      final v => _number(v),
    },
    of: switch (json['of']) {
      null => null,
      final v => AddedBookOf.fromJson(v as Json),
    },
    library: switch (json['library']) {
      null => null,
      final v => v as String,
    },
  );

  final AddedBookChangeKind kind;
  final String? from;
  final String? to;
  final AddedBookPlace? series;
  final double? number;
  final AddedBookOf? of;
  final String? library;

  Json toJson() => {
    'kind': kind.toJson(),
    if (from != null) 'from': from!,
    if (to != null) 'to': to!,
    if (series != null) 'series': series!.toJson(),
    if (number != null) 'number': number!,
    if (of != null) 'of': of!.toJson(),
    if (library != null) 'library': library!,
  };
}

enum AddedBookChangeKind {
  author('author'),
  series('series'),
  edition('edition');

  const AddedBookChangeKind(this.wire);
  final String wire;

  static AddedBookChangeKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AddedBookChangeKind: $value'),
  );

  String toJson() => wire;
}

final class AddedBookDetail {
  const AddedBookDetail({
    required this.field,
    required this.value,
    required this.source,
    required this.editable,
  });

  factory AddedBookDetail.fromJson(Json json) => AddedBookDetail(
    field: switch (json['field']) {
      final v? => v as String,
      _ => throw const FormatException('field'),
    },
    value: switch (json['value']) {
      null => null,
      final v => v as Object,
    },
    source: switch (json['source']) {
      final v? => AddedBookDetailSource.fromJson(v as Json),
      _ => throw const FormatException('source'),
    },
    editable: switch (json['editable']) {
      final v? => v as bool,
      _ => throw const FormatException('editable'),
    },
  );

  final String field;
  final Object? value;
  final AddedBookDetailSource source;
  final bool editable;

  Json toJson() => {
    'field': field,
    'value': value == null ? null : value!,
    'source': source.toJson(),
    'editable': editable,
  };
}

final class AddedBookDetailInput {
  const AddedBookDetailInput({required this.value});

  factory AddedBookDetailInput.fromJson(Json json) => AddedBookDetailInput(
    value: switch (json['value']) {
      null => null,
      final v => v as Object,
    },
  );

  final Object? value;

  Json toJson() => {'value': value == null ? null : value!};
}

final class AddedBookDetailSource {
  const AddedBookDetailSource({
    required this.kind,
    this.you,
    this.id,
    this.name_,
    this.link,
  });

  factory AddedBookDetailSource.fromJson(Json json) => AddedBookDetailSource(
    kind: switch (json['kind']) {
      final v? => AddedBookDetailSourceKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    you: switch (json['you']) {
      null => null,
      final v => v as bool,
    },
    id: switch (json['id']) {
      null => null,
      final v => v as String,
    },
    name_: switch (json['name']) {
      null => null,
      final v => v as String,
    },
    link: switch (json['link']) {
      null => null,
      final v => v as String,
    },
  );

  final AddedBookDetailSourceKind kind;
  final bool? you;
  final String? id;
  final String? name_;
  final String? link;

  Json toJson() => {
    'kind': kind.toJson(),
    if (you != null) 'you': you!,
    if (id != null) 'id': id!,
    if (name_ != null) 'name': name_!,
    if (link != null) 'link': link!,
  };
}

enum AddedBookDetailSourceKind {
  file('file'),
  person('person'),
  library('library'),
  source('source'),
  connection('connection');

  const AddedBookDetailSourceKind(this.wire);
  final String wire;

  static AddedBookDetailSourceKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown AddedBookDetailSourceKind: $value'),
  );

  String toJson() => wire;
}

final class AddedBookDetails {
  const AddedBookDetails({
    this.library,
    required this.identifiers,
    required this.fields,
  });

  factory AddedBookDetails.fromJson(Json json) => AddedBookDetails(
    library: switch (json['library']) {
      null => null,
      final v => AddedBookDetailsLibrary.fromJson(v as Json),
    },
    identifiers: switch (json['identifiers']) {
      final v? => [
        for (final e in v as List) AddedBookIdentifier.fromJson(e as Json),
      ],
      _ => throw const FormatException('identifiers'),
    },
    fields: switch (json['fields']) {
      final v? => [
        for (final e in v as List) AddedBookDetail.fromJson(e as Json),
      ],
      _ => throw const FormatException('fields'),
    },
  );

  final AddedBookDetailsLibrary? library;
  final List<AddedBookIdentifier> identifiers;
  final List<AddedBookDetail> fields;

  Json toJson() => {
    if (library != null) 'library': library!.toJson(),
    'identifiers': [for (final e in identifiers) e.toJson()],
    'fields': [for (final e in fields) e.toJson()],
  };
}

final class AddedBookDetailsLibrary {
  const AddedBookDetailsLibrary({required this.name_});

  factory AddedBookDetailsLibrary.fromJson(Json json) =>
      AddedBookDetailsLibrary(
        name_: switch (json['name']) {
          final v? => v as String,
          _ => throw const FormatException('name'),
        },
      );

  final String name_;

  Json toJson() => {'name': name_};
}

final class AddedBookFitted {
  const AddedBookFitted({
    required this.changes,
    required this.missing,
    required this.double_,
    required this.undo,
  });

  factory AddedBookFitted.fromJson(Json json) => AddedBookFitted(
    changes: switch (json['changes']) {
      final v? => [
        for (final e in v as List) AddedBookChange.fromJson(e as Json),
      ],
      _ => throw const FormatException('changes'),
    },
    missing: switch (json['missing']) {
      final v? => [for (final e in v as List) (e as num).toInt()],
      _ => throw const FormatException('missing'),
    },
    double_: switch (json['double']) {
      final v? => [for (final e in v as List) _number(e)],
      _ => throw const FormatException('double'),
    },
    undo: switch (json['undo']) {
      final v? => v as bool,
      _ => throw const FormatException('undo'),
    },
  );

  final List<AddedBookChange> changes;
  final List<int> missing;
  final List<double> double_;
  final bool undo;

  Json toJson() => {
    'changes': [for (final e in changes) e.toJson()],
    'missing': missing,
    'double': double_,
    'undo': undo,
  };
}

final class AddedBookFound {
  const AddedBookFound({
    required this.id,
    required this.title,
    required this.authors,
    this.series,
    required this.format,
    this.language,
    required this.cover,
  });

  factory AddedBookFound.fromJson(Json json) => AddedBookFound(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    authors: switch (json['authors']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('authors'),
    },
    series: switch (json['series']) {
      null => null,
      final v => AddedBookSeries.fromJson(v as Json),
    },
    format: switch (json['format']) {
      final v? => v as String,
      _ => throw const FormatException('format'),
    },
    language: switch (json['language']) {
      null => null,
      final v => v as String,
    },
    cover: switch (json['cover']) {
      final v? => v as bool,
      _ => throw const FormatException('cover'),
    },
  );

  final String id;
  final String title;
  final List<String> authors;
  final AddedBookSeries? series;
  final String format;
  final String? language;
  final bool cover;

  Json toJson() => {
    'id': id,
    'title': title,
    'authors': authors,
    if (series != null) 'series': series!.toJson(),
    'format': format,
    if (language != null) 'language': language!,
    'cover': cover,
  };
}

final class AddedBookIdentifier {
  const AddedBookIdentifier({
    required this.kind,
    required this.value,
    required this.source,
  });

  factory AddedBookIdentifier.fromJson(Json json) => AddedBookIdentifier(
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    value: switch (json['value']) {
      final v? => v as String,
      _ => throw const FormatException('value'),
    },
    source: switch (json['source']) {
      final v? => AddedBookDetailSource.fromJson(v as Json),
      _ => throw const FormatException('source'),
    },
  );

  final String kind;
  final String value;
  final AddedBookDetailSource source;

  Json toJson() => {'kind': kind, 'value': value, 'source': source.toJson()};
}

enum AddedBookIdentity {
  looking('looking'),
  certain('certain'),
  asking('asking'),
  unknown('unknown');

  const AddedBookIdentity(this.wire);
  final String wire;

  static AddedBookIdentity fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AddedBookIdentity: $value'),
  );

  String toJson() => wire;
}

final class AddedBookInput {
  const AddedBookInput({
    required this.key,
    required this.name_,
    required this.bytes,
    this.sha256,
    this.audience,
  });

  factory AddedBookInput.fromJson(Json json) => AddedBookInput(
    key: switch (json['key']) {
      final v? => v as String,
      _ => throw const FormatException('key'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    bytes: switch (json['bytes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('bytes'),
    },
    sha256: switch (json['sha256']) {
      null => null,
      final v => v as String,
    },
    audience: switch (json['audience']) {
      null => null,
      final v => AddedBookAudience.fromJson(v),
    },
  );

  final String key;
  final String name_;
  final int bytes;
  final String? sha256;
  final AddedBookAudience? audience;

  Json toJson() => {
    'key': key,
    'name': name_,
    'bytes': bytes,
    if (sha256 != null) 'sha256': sha256!,
    if (audience != null) 'audience': audience!.toJson(),
  };
}

final class AddedBookLimits {
  const AddedBookLimits({
    required this.bytes,
    required this.part,
    required this.open,
    required this.formats,
  });

  factory AddedBookLimits.fromJson(Json json) => AddedBookLimits(
    bytes: switch (json['bytes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('bytes'),
    },
    part: switch (json['part']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('part'),
    },
    open: switch (json['open']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('open'),
    },
    formats: switch (json['formats']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('formats'),
    },
  );

  final int bytes;
  final int part;
  final int open;
  final List<String> formats;

  Json toJson() => {
    'bytes': bytes,
    'part': part,
    'open': open,
    'formats': formats,
  };
}

final class AddedBookLookup {
  const AddedBookLookup({
    required this.identity,
    required this.filling,
    this.silent,
    this.nobodyAnswered,
  });

  factory AddedBookLookup.fromJson(Json json) => AddedBookLookup(
    identity: switch (json['identity']) {
      final v? => AddedBookIdentity.fromJson(v),
      _ => throw const FormatException('identity'),
    },
    filling: switch (json['filling']) {
      final v? => v as bool,
      _ => throw const FormatException('filling'),
    },
    silent: switch (json['silent']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    nobodyAnswered: switch (json['nobodyAnswered']) {
      null => null,
      final v => v as bool,
    },
  );

  final AddedBookIdentity identity;
  final bool filling;
  final List<String>? silent;
  final bool? nobodyAnswered;

  Json toJson() => {
    'identity': identity.toJson(),
    'filling': filling,
    if (silent != null) 'silent': silent!,
    if (nobodyAnswered != null) 'nobodyAnswered': nobodyAnswered!,
  };
}

enum AddedBookNotLookedUp {
  keptFromAi('kept_from_ai'),
  unavailable('unavailable');

  const AddedBookNotLookedUp(this.wire);
  final String wire;

  static AddedBookNotLookedUp fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AddedBookNotLookedUp: $value'),
  );

  String toJson() => wire;
}

final class AddedBookOf {
  const AddedBookOf({required this.id, required this.title});

  factory AddedBookOf.fromJson(Json json) => AddedBookOf(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
  );

  final String id;
  final String title;

  Json toJson() => {'id': id, 'title': title};
}

final class AddedBookPlace {
  const AddedBookPlace({required this.id, required this.name_});

  factory AddedBookPlace.fromJson(Json json) => AddedBookPlace(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
  );

  final String id;
  final String name_;

  Json toJson() => {'id': id, 'name': name_};
}

final class AddedBookQuestion {
  const AddedBookQuestion({
    required this.id,
    required this.about,
    required this.subject,
    required this.candidates,
  });

  factory AddedBookQuestion.fromJson(Json json) => AddedBookQuestion(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    about: switch (json['about']) {
      final v? => AddedBookAbout.fromJson(v),
      _ => throw const FormatException('about'),
    },
    subject: switch (json['subject']) {
      final v? => v as String,
      _ => throw const FormatException('subject'),
    },
    candidates: switch (json['candidates']) {
      final v? => [
        for (final e in v as List) AddedBookCandidate.fromJson(e as Json),
      ],
      _ => throw const FormatException('candidates'),
    },
  );

  final String id;
  final AddedBookAbout about;
  final String subject;
  final List<AddedBookCandidate> candidates;

  Json toJson() => {
    'id': id,
    'about': about.toJson(),
    'subject': subject,
    'candidates': [for (final e in candidates) e.toJson()],
  };
}

enum AddedBookReason {
  unsupported('unsupported'),
  protected('protected'),
  damaged('damaged'),
  chapterTooLong('chapter_too_long'),
  empty('empty'),
  changed('changed'),
  noSpace('no_space'),
  server('server');

  const AddedBookReason(this.wire);
  final String wire;

  static AddedBookReason fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AddedBookReason: $value'),
  );

  String toJson() => wire;
}

final class AddedBookSearch {
  const AddedBookSearch({this.title, this.author, this.isbn});

  factory AddedBookSearch.fromJson(Json json) => AddedBookSearch(
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    author: switch (json['author']) {
      null => null,
      final v => v as String,
    },
    isbn: switch (json['isbn']) {
      null => null,
      final v => v as String,
    },
  );

  final String? title;
  final String? author;
  final String? isbn;

  Json toJson() => {
    if (title != null) 'title': title!,
    if (author != null) 'author': author!,
    if (isbn != null) 'isbn': isbn!,
  };
}

final class AddedBookSearched {
  const AddedBookSearched({
    required this.question,
    required this.candidates,
    required this.silent,
  });

  factory AddedBookSearched.fromJson(Json json) => AddedBookSearched(
    question: switch (json['question']) {
      final v? => v as String,
      _ => throw const FormatException('question'),
    },
    candidates: switch (json['candidates']) {
      final v? => [
        for (final e in v as List) AddedBookCandidate.fromJson(e as Json),
      ],
      _ => throw const FormatException('candidates'),
    },
    silent: switch (json['silent']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('silent'),
    },
  );

  final String question;
  final List<AddedBookCandidate> candidates;
  final List<String> silent;

  Json toJson() => {
    'question': question,
    'candidates': [for (final e in candidates) e.toJson()],
    'silent': silent,
  };
}

final class AddedBookSeries {
  const AddedBookSeries({this.id, required this.name_, this.number});

  factory AddedBookSeries.fromJson(Json json) => AddedBookSeries(
    id: switch (json['id']) {
      null => null,
      final v => v as String,
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    number: switch (json['number']) {
      null => null,
      final v => _number(v),
    },
  );

  final String? id;
  final String name_;
  final double? number;

  Json toJson() => {
    if (id != null) 'id': id!,
    'name': name_,
    if (number != null) 'number': number!,
  };
}

enum AddedBookState {
  uploading('uploading'),
  checking('checking'),
  added('added'),
  alreadyThere('already_there'),
  failed('failed');

  const AddedBookState(this.wire);
  final String wire;

  static AddedBookState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AddedBookState: $value'),
  );

  String toJson() => wire;
}

enum AddedBookWhy {
  identifier('identifier'),
  name_('name'),
  author('author'),
  number('number');

  const AddedBookWhy(this.wire);
  final String wire;

  static AddedBookWhy fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AddedBookWhy: $value'),
  );

  String toJson() => wire;
}

final class AddedBooks {
  const AddedBooks({
    required this.limits,
    required this.mayAdd,
    this.mayLookUp,
    required this.startsAs,
    required this.items,
  });

  factory AddedBooks.fromJson(Json json) => AddedBooks(
    limits: switch (json['limits']) {
      final v? => AddedBookLimits.fromJson(v as Json),
      _ => throw const FormatException('limits'),
    },
    mayAdd: switch (json['mayAdd']) {
      final v? => v as bool,
      _ => throw const FormatException('mayAdd'),
    },
    mayLookUp: switch (json['mayLookUp']) {
      null => null,
      final v => v as bool,
    },
    startsAs: switch (json['startsAs']) {
      final v? => AddedBookAudience.fromJson(v),
      _ => throw const FormatException('startsAs'),
    },
    items: switch (json['items']) {
      final v? => [for (final e in v as List) AddedBook.fromJson(e as Json)],
      _ => throw const FormatException('items'),
    },
  );

  final AddedBookLimits limits;
  final bool mayAdd;
  final bool? mayLookUp;
  final AddedBookAudience startsAs;
  final List<AddedBook> items;

  Json toJson() => {
    'limits': limits.toJson(),
    'mayAdd': mayAdd,
    if (mayLookUp != null) 'mayLookUp': mayLookUp!,
    'startsAs': startsAs.toJson(),
    'items': [for (final e in items) e.toJson()],
  };
}

enum AddressChoiceReach {
  private('private'),
  public('public');

  const AddressChoiceReach(this.wire);
  final String wire;

  static AddressChoiceReach fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AddressChoiceReach: $value'),
  );

  String toJson() => wire;
}

final class AddressChoice {
  const AddressChoice({this.reach});

  factory AddressChoice.fromJson(Json json) => AddressChoice(
    reach: switch (json['reach']) {
      null => null,
      final v => AddressChoiceReach.fromJson(v),
    },
  );

  final AddressChoiceReach? reach;

  Json toJson() => {if (reach != null) 'reach': reach!.toJson()};
}

final class AdminAccess {
  const AdminAccess({
    required this.linked,
    required this.trusted,
    required this.open,
    required this.canLink,
    this.afterCode,
    this.unclaimed,
    this.appointedUntil,
    required this.canAsk,
    required this.password,
    required this.passkey,
    required this.deviceSecret,
    this.approval,
  });

  factory AdminAccess.fromJson(Json json) => AdminAccess(
    linked: switch (json['linked']) {
      final v? => v as bool,
      _ => throw const FormatException('linked'),
    },
    trusted: switch (json['trusted']) {
      final v? => v as bool,
      _ => throw const FormatException('trusted'),
    },
    open: switch (json['open']) {
      final v? => v as bool,
      _ => throw const FormatException('open'),
    },
    canLink: switch (json['canLink']) {
      final v? => v as bool,
      _ => throw const FormatException('canLink'),
    },
    afterCode: switch (json['afterCode']) {
      null => null,
      final v => v as bool,
    },
    unclaimed: switch (json['unclaimed']) {
      null => null,
      final v => v as bool,
    },
    appointedUntil: switch (json['appointedUntil']) {
      null => null,
      final v => (v as num).toInt(),
    },
    canAsk: switch (json['canAsk']) {
      final v? => v as bool,
      _ => throw const FormatException('canAsk'),
    },
    password: switch (json['password']) {
      final v? => v as bool,
      _ => throw const FormatException('password'),
    },
    passkey: switch (json['passkey']) {
      final v? => v as bool,
      _ => throw const FormatException('passkey'),
    },
    deviceSecret: switch (json['deviceSecret']) {
      final v? => v as bool,
      _ => throw const FormatException('deviceSecret'),
    },
    approval: switch (json['approval']) {
      null => null,
      final v => AdminApproval.fromJson(v as Json),
    },
  );

  final bool linked;
  final bool trusted;
  final bool open;
  final bool canLink;
  final bool? afterCode;
  final bool? unclaimed;
  final int? appointedUntil;
  final bool canAsk;
  final bool password;
  final bool passkey;
  final bool deviceSecret;
  final AdminApproval? approval;

  Json toJson() => {
    'linked': linked,
    'trusted': trusted,
    'open': open,
    'canLink': canLink,
    if (afterCode != null) 'afterCode': afterCode!,
    if (unclaimed != null) 'unclaimed': unclaimed!,
    if (appointedUntil != null) 'appointedUntil': appointedUntil!,
    'canAsk': canAsk,
    'password': password,
    'passkey': passkey,
    'deviceSecret': deviceSecret,
    if (approval != null) 'approval': approval!.toJson(),
  };
}

final class AdminAccountCreated {
  const AdminAccountCreated({required this.recoveryCode, this.deviceSecret});

  factory AdminAccountCreated.fromJson(Json json) => AdminAccountCreated(
    recoveryCode: switch (json['recoveryCode']) {
      final v? => v as String,
      _ => throw const FormatException('recoveryCode'),
    },
    deviceSecret: switch (json['deviceSecret']) {
      null => null,
      final v => v as String,
    },
  );

  final String recoveryCode;
  final String? deviceSecret;

  Json toJson() => {
    'recoveryCode': recoveryCode,
    if (deviceSecret != null) 'deviceSecret': deviceSecret!,
  };
}

final class AdminAccountRequest {
  const AdminAccountRequest({
    required this.username,
    required this.password,
    this.afterCode,
    required this.deviceSecret,
  });

  factory AdminAccountRequest.fromJson(Json json) => AdminAccountRequest(
    username: switch (json['username']) {
      final v? => v as String,
      _ => throw const FormatException('username'),
    },
    password: switch (json['password']) {
      final v? => v as String,
      _ => throw const FormatException('password'),
    },
    afterCode: switch (json['afterCode']) {
      null => null,
      final v => v as bool,
    },
    deviceSecret: switch (json['deviceSecret']) {
      final v? => v as bool,
      _ => throw const FormatException('deviceSecret'),
    },
  );

  final String username;
  final String password;
  final bool? afterCode;
  final bool deviceSecret;

  Json toJson() => {
    'username': username,
    'password': password,
    if (afterCode != null) 'afterCode': afterCode!,
    'deviceSecret': deviceSecret,
  };
}

final class AdminAiTasks {
  const AdminAiTasks({this.running, this.recent, this.readersRunning});

  factory AdminAiTasks.fromJson(Json json) => AdminAiTasks(
    running: switch (json['running']) {
      null => null,
      final v => [for (final e in v as List) AiTask.fromJson(e as Json)],
    },
    recent: switch (json['recent']) {
      null => null,
      final v => [for (final e in v as List) AiTask.fromJson(e as Json)],
    },
    readersRunning: switch (json['readersRunning']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final List<AiTask>? running;
  final List<AiTask>? recent;
  final int? readersRunning;

  Json toJson() => {
    if (running != null) 'running': [for (final e in running!) e.toJson()],
    if (recent != null) 'recent': [for (final e in recent!) e.toJson()],
    if (readersRunning != null) 'readersRunning': readersRunning!,
  };
}

final class AdminApproval {
  const AdminApproval({
    required this.id,
    required this.state,
    required this.requestedAt,
    required this.expiresAt,
  });

  factory AdminApproval.fromJson(Json json) => AdminApproval(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    state: switch (json['state']) {
      final v? => AdminApprovalStatus.fromJson(v),
      _ => throw const FormatException('state'),
    },
    requestedAt: switch (json['requestedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('requestedAt'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
  );

  final String id;
  final AdminApprovalStatus state;
  final int requestedAt;
  final int expiresAt;

  Json toJson() => {
    'id': id,
    'state': state.toJson(),
    'requestedAt': requestedAt,
    'expiresAt': expiresAt,
  };
}

final class AdminApprovalFinish {
  const AdminApprovalFinish({required this.id, required this.deviceSecret});

  factory AdminApprovalFinish.fromJson(Json json) => AdminApprovalFinish(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    deviceSecret: switch (json['deviceSecret']) {
      final v? => v as bool,
      _ => throw const FormatException('deviceSecret'),
    },
  );

  final String id;
  final bool deviceSecret;

  Json toJson() => {'id': id, 'deviceSecret': deviceSecret};
}

final class AdminApprovalRequest {
  const AdminApprovalRequest({
    required this.id,
    this.device,
    required this.kind,
    required this.account,
    required this.requestedAt,
    required this.expiresAt,
  });

  factory AdminApprovalRequest.fromJson(Json json) => AdminApprovalRequest(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    device: switch (json['device']) {
      null => null,
      final v => v as String,
    },
    kind: switch (json['kind']) {
      final v? => SignedInDeviceKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    account: switch (json['account']) {
      final v? => v as String,
      _ => throw const FormatException('account'),
    },
    requestedAt: switch (json['requestedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('requestedAt'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
  );

  final String id;
  final String? device;
  final SignedInDeviceKind kind;
  final String account;
  final int requestedAt;
  final int expiresAt;

  Json toJson() => {
    'id': id,
    if (device != null) 'device': device!,
    'kind': kind.toJson(),
    'account': account,
    'requestedAt': requestedAt,
    'expiresAt': expiresAt,
  };
}

final class AdminApprovalRequests {
  const AdminApprovalRequests({required this.requests});

  factory AdminApprovalRequests.fromJson(Json json) => AdminApprovalRequests(
    requests: switch (json['requests']) {
      final v? => [
        for (final e in v as List) AdminApprovalRequest.fromJson(e as Json),
      ],
      _ => throw const FormatException('requests'),
    },
  );

  final List<AdminApprovalRequest> requests;

  Json toJson() => {
    'requests': [for (final e in requests) e.toJson()],
  };
}

enum AdminApprovalStatus {
  waiting('waiting'),
  approved('approved'),
  refused('refused');

  const AdminApprovalStatus(this.wire);
  final String wire;

  static AdminApprovalStatus fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AdminApprovalStatus: $value'),
  );

  String toJson() => wire;
}

final class AdminAuthor {
  const AdminAuthor({
    required this.id,
    required this.choices,
    this.found,
    this.biography,
    this.portrait,
    this.years,
  });

  factory AdminAuthor.fromJson(Json json) => AdminAuthor(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    choices: switch (json['choices']) {
      final v? => AuthorChoices.fromJson(v as Json),
      _ => throw const FormatException('choices'),
    },
    found: switch (json['found']) {
      null => null,
      final v => AuthorFound.fromJson(v as Json),
    },
    biography: switch (json['biography']) {
      null => null,
      final v => AuthorBiography.fromJson(v as Json),
    },
    portrait: switch (json['portrait']) {
      null => null,
      final v => AuthorPortrait.fromJson(v as Json),
    },
    years: switch (json['years']) {
      null => null,
      final v => AuthorYears.fromJson(v as Json),
    },
  );

  final String id;
  final AuthorChoices choices;
  final AuthorFound? found;
  final AuthorBiography? biography;
  final AuthorPortrait? portrait;
  final AuthorYears? years;

  Json toJson() => {
    'id': id,
    'choices': choices.toJson(),
    if (found != null) 'found': found!.toJson(),
    if (biography != null) 'biography': biography!.toJson(),
    if (portrait != null) 'portrait': portrait!.toJson(),
    if (years != null) 'years': years!.toJson(),
  };
}

enum AdminCredentialKind {
  library('library'),
  intelligence('intelligence');

  const AdminCredentialKind(this.wire);
  final String wire;

  static AdminCredentialKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AdminCredentialKind: $value'),
  );

  String toJson() => wire;
}

enum AdminCredentialState {
  linked('linked'),
  needsRelink('needs_relink'),
  expired('expired');

  const AdminCredentialState(this.wire);
  final String wire;

  static AdminCredentialState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AdminCredentialState: $value'),
  );

  String toJson() => wire;
}

final class AdminCredential {
  const AdminCredential({
    required this.kind,
    required this.provider,
    required this.state,
    required this.updatedAt,
  });

  factory AdminCredential.fromJson(Json json) => AdminCredential(
    kind: switch (json['kind']) {
      final v? => AdminCredentialKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    state: switch (json['state']) {
      final v? => AdminCredentialState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
  );

  final AdminCredentialKind kind;
  final String provider;
  final AdminCredentialState state;
  final int updatedAt;

  Json toJson() => {
    'kind': kind.toJson(),
    'provider': provider,
    'state': state.toJson(),
    'updatedAt': updatedAt,
  };
}

final class AdminDecision {
  const AdminDecision({
    required this.decision,
    this.password,
    this.deviceSecret,
  });

  factory AdminDecision.fromJson(Json json) => AdminDecision(
    decision: switch (json['decision']) {
      final v? => AdminDecisionChoice.fromJson(v),
      _ => throw const FormatException('decision'),
    },
    password: switch (json['password']) {
      null => null,
      final v => v as String,
    },
    deviceSecret: switch (json['deviceSecret']) {
      null => null,
      final v => v as String,
    },
  );

  final AdminDecisionChoice decision;
  final String? password;
  final String? deviceSecret;

  Json toJson() => {
    'decision': decision.toJson(),
    if (password != null) 'password': password!,
    if (deviceSecret != null) 'deviceSecret': deviceSecret!,
  };
}

enum AdminDecisionChoice {
  approve('approve'),
  refuse('refuse'),
  signOut('sign_out');

  const AdminDecisionChoice(this.wire);
  final String wire;

  static AdminDecisionChoice fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AdminDecisionChoice: $value'),
  );

  String toJson() => wire;
}

final class AdminDevice {
  const AdminDevice({
    required this.id,
    required this.name_,
    required this.expiresAt,
  });

  factory AdminDevice.fromJson(Json json) => AdminDevice(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
  );

  final String id;
  final String name_;
  final int expiresAt;

  Json toJson() => {'id': id, 'name': name_, 'expiresAt': expiresAt};
}

final class AdminDeviceSecret {
  const AdminDeviceSecret({this.deviceSecret});

  factory AdminDeviceSecret.fromJson(Json json) => AdminDeviceSecret(
    deviceSecret: switch (json['deviceSecret']) {
      null => null,
      final v => v as String,
    },
  );

  final String? deviceSecret;

  Json toJson() => {if (deviceSecret != null) 'deviceSecret': deviceSecret!};
}

final class AdminHome {
  const AdminHome({
    required this.ai,
    required this.aiAvailable,
    this.frozen,
    this.pinned,
    required this.holidays,
    required this.themes,
    required this.dates,
    required this.today,
    required this.tomorrow,
  });

  factory AdminHome.fromJson(Json json) => AdminHome(
    ai: switch (json['ai']) {
      final v? => v as bool,
      _ => throw const FormatException('ai'),
    },
    aiAvailable: switch (json['aiAvailable']) {
      final v? => v as bool,
      _ => throw const FormatException('aiAvailable'),
    },
    frozen: switch (json['frozen']) {
      null => null,
      final v => v as String,
    },
    pinned: switch (json['pinned']) {
      null => null,
      final v => v as String,
    },
    holidays: switch (json['holidays']) {
      final v? => v as bool,
      _ => throw const FormatException('holidays'),
    },
    themes: switch (json['themes']) {
      final v? => [
        for (final e in v as List) AdminHomeTheme.fromJson(e as Json),
      ],
      _ => throw const FormatException('themes'),
    },
    dates: switch (json['dates']) {
      final v? => [
        for (final e in v as List) AdminHomeDate.fromJson(e as Json),
      ],
      _ => throw const FormatException('dates'),
    },
    today: switch (json['today']) {
      final v? => AdminHomeEdition.fromJson(v as Json),
      _ => throw const FormatException('today'),
    },
    tomorrow: switch (json['tomorrow']) {
      final v? => AdminHomeEdition.fromJson(v as Json),
      _ => throw const FormatException('tomorrow'),
    },
  );

  final bool ai;
  final bool aiAvailable;
  final String? frozen;
  final String? pinned;
  final bool holidays;
  final List<AdminHomeTheme> themes;
  final List<AdminHomeDate> dates;
  final AdminHomeEdition today;
  final AdminHomeEdition tomorrow;

  Json toJson() => {
    'ai': ai,
    'aiAvailable': aiAvailable,
    if (frozen != null) 'frozen': frozen!,
    if (pinned != null) 'pinned': pinned!,
    'holidays': holidays,
    'themes': [for (final e in themes) e.toJson()],
    'dates': [for (final e in dates) e.toJson()],
    'today': today.toJson(),
    'tomorrow': tomorrow.toJson(),
  };
}

final class AdminHomeChange {
  const AdminHomeChange({
    this.ai,
    this.frozen,
    this.pin,
    this.turnOff,
    this.turnOn,
    this.holidays,
  });

  factory AdminHomeChange.fromJson(Json json) => AdminHomeChange(
    ai: switch (json['ai']) {
      null => null,
      final v => v as bool,
    },
    frozen: switch (json['frozen']) {
      null => null,
      final v => v as bool,
    },
    pin: switch (json['pin']) {
      null => null,
      final v => v as String,
    },
    turnOff: switch (json['turnOff']) {
      null => null,
      final v => v as String,
    },
    turnOn: switch (json['turnOn']) {
      null => null,
      final v => v as String,
    },
    holidays: switch (json['holidays']) {
      null => null,
      final v => v as bool,
    },
  );

  final bool? ai;
  final bool? frozen;
  final String? pin;
  final String? turnOff;
  final String? turnOn;
  final bool? holidays;

  Json toJson() => {
    if (ai != null) 'ai': ai!,
    if (frozen != null) 'frozen': frozen!,
    if (pin != null) 'pin': pin!,
    if (turnOff != null) 'turnOff': turnOff!,
    if (turnOn != null) 'turnOn': turnOn!,
    if (holidays != null) 'holidays': holidays!,
  };
}

final class AdminHomeDate {
  const AdminHomeDate({
    required this.id,
    required this.title,
    required this.starts,
    required this.ends,
    required this.words,
    required this.yearly,
    required this.off,
  });

  factory AdminHomeDate.fromJson(Json json) => AdminHomeDate(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    starts: switch (json['starts']) {
      final v? => v as String,
      _ => throw const FormatException('starts'),
    },
    ends: switch (json['ends']) {
      final v? => v as String,
      _ => throw const FormatException('ends'),
    },
    words: switch (json['words']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('words'),
    },
    yearly: switch (json['yearly']) {
      final v? => v as bool,
      _ => throw const FormatException('yearly'),
    },
    off: switch (json['off']) {
      final v? => v as bool,
      _ => throw const FormatException('off'),
    },
  );

  final String id;
  final String title;
  final String starts;
  final String ends;
  final List<String> words;
  final bool yearly;
  final bool off;

  Json toJson() => {
    'id': id,
    'title': title,
    'starts': starts,
    'ends': ends,
    'words': words,
    'yearly': yearly,
    'off': off,
  };
}

final class AdminHomeDateInput {
  const AdminHomeDateInput({
    required this.title,
    required this.starts,
    required this.ends,
    this.words,
    this.yearly,
  });

  factory AdminHomeDateInput.fromJson(Json json) => AdminHomeDateInput(
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    starts: switch (json['starts']) {
      final v? => v as String,
      _ => throw const FormatException('starts'),
    },
    ends: switch (json['ends']) {
      final v? => v as String,
      _ => throw const FormatException('ends'),
    },
    words: switch (json['words']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    yearly: switch (json['yearly']) {
      null => null,
      final v => v as bool,
    },
  );

  final String title;
  final String starts;
  final String ends;
  final List<String>? words;
  final bool? yearly;

  Json toJson() => {
    'title': title,
    'starts': starts,
    'ends': ends,
    if (words != null) 'words': words!,
    if (yearly != null) 'yearly': yearly!,
  };
}

enum AdminHomeEditionSource {
  rules('rules'),
  model('model');

  const AdminHomeEditionSource(this.wire);
  final String wire;

  static AdminHomeEditionSource fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown AdminHomeEditionSource: $value'),
  );

  String toJson() => wire;
}

final class AdminHomeEdition {
  const AdminHomeEdition({
    required this.day,
    required this.source,
    required this.rows,
  });

  factory AdminHomeEdition.fromJson(Json json) => AdminHomeEdition(
    day: switch (json['day']) {
      final v? => v as String,
      _ => throw const FormatException('day'),
    },
    source: switch (json['source']) {
      final v? => AdminHomeEditionSource.fromJson(v),
      _ => throw const FormatException('source'),
    },
    rows: switch (json['rows']) {
      final v? => [for (final e in v as List) AdminHomeRow.fromJson(e as Json)],
      _ => throw const FormatException('rows'),
    },
  );

  final String day;
  final AdminHomeEditionSource source;
  final List<AdminHomeRow> rows;

  Json toJson() => {
    'day': day,
    'source': source.toJson(),
    'rows': [for (final e in rows) e.toJson()],
  };
}

final class AdminHomeRow {
  const AdminHomeRow({
    required this.theme,
    required this.title,
    required this.why,
    required this.accent,
    required this.books,
    required this.sample,
    required this.lead,
    required this.pinned,
  });

  factory AdminHomeRow.fromJson(Json json) => AdminHomeRow(
    theme: switch (json['theme']) {
      final v? => v as String,
      _ => throw const FormatException('theme'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    why: switch (json['why']) {
      final v? => v as String,
      _ => throw const FormatException('why'),
    },
    accent: switch (json['accent']) {
      final v? => v as String,
      _ => throw const FormatException('accent'),
    },
    books: switch (json['books']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('books'),
    },
    sample: switch (json['sample']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('sample'),
    },
    lead: switch (json['lead']) {
      final v? => v as bool,
      _ => throw const FormatException('lead'),
    },
    pinned: switch (json['pinned']) {
      final v? => v as bool,
      _ => throw const FormatException('pinned'),
    },
  );

  final String theme;
  final String title;
  final String why;
  final String accent;
  final int books;
  final List<String> sample;
  final bool lead;
  final bool pinned;

  Json toJson() => {
    'theme': theme,
    'title': title,
    'why': why,
    'accent': accent,
    'books': books,
    'sample': sample,
    'lead': lead,
    'pinned': pinned,
  };
}

final class AdminHomeTheme {
  const AdminHomeTheme({
    required this.id,
    required this.title,
    required this.window,
    required this.showing,
    required this.off,
  });

  factory AdminHomeTheme.fromJson(Json json) => AdminHomeTheme(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    window: switch (json['window']) {
      final v? => v as String,
      _ => throw const FormatException('window'),
    },
    showing: switch (json['showing']) {
      final v? => v as bool,
      _ => throw const FormatException('showing'),
    },
    off: switch (json['off']) {
      final v? => v as bool,
      _ => throw const FormatException('off'),
    },
  );

  final String id;
  final String title;
  final String window;
  final bool showing;
  final bool off;

  Json toJson() => {
    'id': id,
    'title': title,
    'window': window,
    'showing': showing,
    'off': off,
  };
}

final class AdminLibraries {
  const AdminLibraries({required this.libraries, required this.kinds});

  factory AdminLibraries.fromJson(Json json) => AdminLibraries(
    libraries: switch (json['libraries']) {
      final v? => [for (final e in v as List) AdminLibrary.fromJson(e as Json)],
      _ => throw const FormatException('libraries'),
    },
    kinds: switch (json['kinds']) {
      final v? => [for (final e in v as List) LibraryKind.fromJson(e as Json)],
      _ => throw const FormatException('kinds'),
    },
  );

  final List<AdminLibrary> libraries;
  final List<LibraryKind> kinds;

  Json toJson() => {
    'libraries': [for (final e in libraries) e.toJson()],
    'kinds': [for (final e in kinds) e.toJson()],
  };
}

enum AdminLibraryState {
  connected('connected'),
  disabled('disabled'),
  unavailable('unavailable');

  const AdminLibraryState(this.wire);
  final String wire;

  static AdminLibraryState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AdminLibraryState: $value'),
  );

  String toJson() => wire;
}

final class AdminLibrary {
  const AdminLibrary({
    required this.id,
    required this.name_,
    required this.kind,
    required this.location,
    required this.first,
    required this.state,
    required this.books,
    this.accounts = false,
    this.readerAccounts = false,
    this.linkedReaders = 0,
    this.plugin,
  });

  factory AdminLibrary.fromJson(Json json) => AdminLibrary(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    location: switch (json['location']) {
      final v? => v as String,
      _ => throw const FormatException('location'),
    },
    first: switch (json['first']) {
      final v? => v as bool,
      _ => throw const FormatException('first'),
    },
    state: switch (json['state']) {
      final v? => AdminLibraryState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    books: switch (json['books']) {
      null => null,
      final v => (v as num).toInt(),
    },
    accounts: switch (json['accounts']) {
      null => false,
      final v => v as bool,
    },
    readerAccounts: switch (json['readerAccounts']) {
      null => false,
      final v => v as bool,
    },
    linkedReaders: switch (json['linkedReaders']) {
      null => 0,
      final v => (v as num).toInt(),
    },
    plugin: switch (json['plugin']) {
      null => null,
      final v => PluginNeed.fromJson(v as Json),
    },
  );

  final String id;
  final String name_;
  final String kind;
  final String location;
  final bool first;
  final AdminLibraryState state;
  final int? books;
  final bool accounts;
  final bool readerAccounts;
  final int linkedReaders;
  final PluginNeed? plugin;

  Json toJson() => {
    'id': id,
    'name': name_,
    'kind': kind,
    'location': location,
    'first': first,
    'state': state.toJson(),
    'books': books == null ? null : books!,
    'accounts': accounts,
    'readerAccounts': readerAccounts,
    'linkedReaders': linkedReaders,
    if (plugin != null) 'plugin': plugin!.toJson(),
  };
}

final class AdminMetadataJob {
  const AdminMetadataJob({
    required this.id,
    required this.seriesId,
    required this.title,
    required this.reader,
    required this.visibility,
    required this.recipe,
    required this.state,
    required this.attempt,
    required this.completedStages,
    required this.totalStages,
    this.reason,
    required this.createdAt,
    required this.updatedAt,
  });

  factory AdminMetadataJob.fromJson(Json json) => AdminMetadataJob(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    seriesId: switch (json['seriesId']) {
      final v? => v as String,
      _ => throw const FormatException('seriesId'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    reader: switch (json['reader']) {
      final v? => v as String,
      _ => throw const FormatException('reader'),
    },
    visibility: switch (json['visibility']) {
      final v? => v as String,
      _ => throw const FormatException('visibility'),
    },
    recipe: switch (json['recipe']) {
      final v? => v as String,
      _ => throw const FormatException('recipe'),
    },
    state: switch (json['state']) {
      final v? => v as String,
      _ => throw const FormatException('state'),
    },
    attempt: switch (json['attempt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('attempt'),
    },
    completedStages: switch (json['completedStages']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('completedStages'),
    },
    totalStages: switch (json['totalStages']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('totalStages'),
    },
    reason: switch (json['reason']) {
      null => null,
      final v => v as String,
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
  );

  final String id;
  final String seriesId;
  final String title;
  final String reader;
  final String visibility;
  final String recipe;
  final String state;
  final int attempt;
  final int completedStages;
  final int totalStages;
  final String? reason;
  final int createdAt;
  final int updatedAt;

  Json toJson() => {
    'id': id,
    'seriesId': seriesId,
    'title': title,
    'reader': reader,
    'visibility': visibility,
    'recipe': recipe,
    'state': state,
    'attempt': attempt,
    'completedStages': completedStages,
    'totalStages': totalStages,
    if (reason != null) 'reason': reason!,
    'createdAt': createdAt,
    'updatedAt': updatedAt,
  };
}

final class AdminMetadataJobs {
  const AdminMetadataJobs({
    required this.jobs,
    required this.running,
    required this.queued,
    required this.failed,
  });

  factory AdminMetadataJobs.fromJson(Json json) => AdminMetadataJobs(
    jobs: switch (json['jobs']) {
      final v? => [
        for (final e in v as List) AdminMetadataJob.fromJson(e as Json),
      ],
      _ => throw const FormatException('jobs'),
    },
    running: switch (json['running']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('running'),
    },
    queued: switch (json['queued']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('queued'),
    },
    failed: switch (json['failed']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('failed'),
    },
  );

  final List<AdminMetadataJob> jobs;
  final int running;
  final int queued;
  final int failed;

  Json toJson() => {
    'jobs': [for (final e in jobs) e.toJson()],
    'running': running,
    'queued': queued,
    'failed': failed,
  };
}

final class AdminMusic {
  const AdminMusic({required this.sources});

  factory AdminMusic.fromJson(Json json) => AdminMusic(
    sources: switch (json['sources']) {
      final v? => [
        for (final e in v as List) AdminMusicSource.fromJson(e as Json),
      ],
      _ => throw const FormatException('sources'),
    },
  );

  final List<AdminMusicSource> sources;

  Json toJson() => {
    'sources': [for (final e in sources) e.toJson()],
  };
}

final class AdminMusicSource {
  const AdminMusicSource({
    required this.id,
    required this.name_,
    required this.readers,
    this.folders,
  });

  factory AdminMusicSource.fromJson(Json json) => AdminMusicSource(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    readers: switch (json['readers']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('readers'),
    },
    folders: switch (json['folders']) {
      null => null,
      final v => PluginFolders.fromJson(v as Json),
    },
  );

  final String id;
  final String name_;
  final List<String> readers;
  final PluginFolders? folders;

  Json toJson() => {
    'id': id,
    'name': name_,
    'readers': readers,
    if (folders != null) 'folders': folders!.toJson(),
  };
}

final class AdminOpenRequest {
  const AdminOpenRequest({
    this.password,
    this.deviceSecret,
    this.newDeviceSecret,
  });

  factory AdminOpenRequest.fromJson(Json json) => AdminOpenRequest(
    password: switch (json['password']) {
      null => null,
      final v => v as String,
    },
    deviceSecret: switch (json['deviceSecret']) {
      null => null,
      final v => v as String,
    },
    newDeviceSecret: switch (json['newDeviceSecret']) {
      null => null,
      final v => v as bool,
    },
  );

  final String? password;
  final String? deviceSecret;
  final bool? newDeviceSecret;

  Json toJson() => {
    if (password != null) 'password': password!,
    if (deviceSecret != null) 'deviceSecret': deviceSecret!,
    if (newDeviceSecret != null) 'newDeviceSecret': newDeviceSecret!,
  };
}

final class AdminOverview {
  const AdminOverview({
    required this.version,
    required this.uptimeSeconds,
    required this.kavitaOrigin,
    required this.books,
    required this.readers,
    required this.devices,
    required this.plugins,
    required this.pluginsWaiting,
    required this.signInCovers,
    required this.health,
  });

  factory AdminOverview.fromJson(Json json) => AdminOverview(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    uptimeSeconds: switch (json['uptimeSeconds']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('uptimeSeconds'),
    },
    kavitaOrigin: switch (json['kavitaOrigin']) {
      null => null,
      final v => v as String,
    },
    books: switch (json['books']) {
      null => null,
      final v => (v as num).toInt(),
    },
    readers: switch (json['readers']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('readers'),
    },
    devices: switch (json['devices']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('devices'),
    },
    plugins: switch (json['plugins']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('plugins'),
    },
    pluginsWaiting: switch (json['pluginsWaiting']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('pluginsWaiting'),
    },
    signInCovers: switch (json['signInCovers']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('signInCovers'),
    },
    health: switch (json['health']) {
      final v? => ServerHealth.fromJson(v as Json),
      _ => throw const FormatException('health'),
    },
  );

  final String version;
  final int uptimeSeconds;
  final String? kavitaOrigin;
  final int? books;
  final int readers;
  final int devices;
  final int plugins;
  final int pluginsWaiting;
  final int signInCovers;
  final ServerHealth health;

  Json toJson() => {
    'version': version,
    'uptimeSeconds': uptimeSeconds,
    'kavitaOrigin': kavitaOrigin == null ? null : kavitaOrigin!,
    'books': books == null ? null : books!,
    'readers': readers,
    'devices': devices,
    'plugins': plugins,
    'pluginsWaiting': pluginsWaiting,
    'signInCovers': signInCovers,
    'health': health.toJson(),
  };
}

final class AdminReader {
  const AdminReader({
    required this.id,
    required this.name_,
    required this.active,
    required this.signedIn,
    required this.devices,
    this.oidcLinked,
    this.wordPerchAccount,
    this.credentials,
    this.role,
  });

  factory AdminReader.fromJson(Json json) => AdminReader(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    active: switch (json['active']) {
      final v? => v as bool,
      _ => throw const FormatException('active'),
    },
    signedIn: switch (json['signedIn']) {
      final v? => v as bool,
      _ => throw const FormatException('signedIn'),
    },
    devices: switch (json['devices']) {
      final v? => [for (final e in v as List) AdminDevice.fromJson(e as Json)],
      _ => throw const FormatException('devices'),
    },
    oidcLinked: switch (json['oidcLinked']) {
      null => null,
      final v => v as bool,
    },
    wordPerchAccount: switch (json['wordPerchAccount']) {
      null => null,
      final v => v as bool,
    },
    credentials: switch (json['credentials']) {
      null => null,
      final v => [
        for (final e in v as List) AdminCredential.fromJson(e as Json),
      ],
    },
    role: switch (json['role']) {
      null => null,
      final v => PersonRole.fromJson(v),
    },
  );

  final String id;
  final String name_;
  final bool active;
  final bool signedIn;
  final List<AdminDevice> devices;
  final bool? oidcLinked;
  final bool? wordPerchAccount;
  final List<AdminCredential>? credentials;
  final PersonRole? role;

  Json toJson() => {
    'id': id,
    'name': name_,
    'active': active,
    'signedIn': signedIn,
    'devices': [for (final e in devices) e.toJson()],
    if (oidcLinked != null) 'oidcLinked': oidcLinked!,
    if (wordPerchAccount != null) 'wordPerchAccount': wordPerchAccount!,
    if (credentials != null)
      'credentials': [for (final e in credentials!) e.toJson()],
    if (role != null) 'role': role!.toJson(),
  };
}

final class AdminReaders {
  const AdminReaders({required this.readers, this.invited});

  factory AdminReaders.fromJson(Json json) => AdminReaders(
    readers: switch (json['readers']) {
      final v? => [for (final e in v as List) AdminReader.fromJson(e as Json)],
      _ => throw const FormatException('readers'),
    },
    invited: switch (json['invited']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final List<AdminReader> readers;
  final List<String>? invited;

  Json toJson() => {
    'readers': [for (final e in readers) e.toJson()],
    if (invited != null) 'invited': invited!,
  };
}

final class AdminRoleChange {
  const AdminRoleChange({required this.role});

  factory AdminRoleChange.fromJson(Json json) => AdminRoleChange(
    role: switch (json['role']) {
      final v? => PersonRole.fromJson(v),
      _ => throw const FormatException('role'),
    },
  );

  final PersonRole role;

  Json toJson() => {'role': role.toJson()};
}

final class AdminTidy {
  const AdminTidy({required this.suggestions, required this.done});

  factory AdminTidy.fromJson(Json json) => AdminTidy(
    suggestions: switch (json['suggestions']) {
      final v? => [
        for (final e in v as List) TidySuggestion.fromJson(e as Json),
      ],
      _ => throw const FormatException('suggestions'),
    },
    done: switch (json['done']) {
      final v? => [for (final e in v as List) TidyStep.fromJson(e as Json)],
      _ => throw const FormatException('done'),
    },
  );

  final List<TidySuggestion> suggestions;
  final List<TidyStep> done;

  Json toJson() => {
    'suggestions': [for (final e in suggestions) e.toJson()],
    'done': [for (final e in done) e.toJson()],
  };
}

final class AdminTrustRequest {
  const AdminTrustRequest({
    this.password,
    this.afterCode,
    required this.deviceSecret,
  });

  factory AdminTrustRequest.fromJson(Json json) => AdminTrustRequest(
    password: switch (json['password']) {
      null => null,
      final v => v as String,
    },
    afterCode: switch (json['afterCode']) {
      null => null,
      final v => v as bool,
    },
    deviceSecret: switch (json['deviceSecret']) {
      final v? => v as bool,
      _ => throw const FormatException('deviceSecret'),
    },
  );

  final String? password;
  final bool? afterCode;
  final bool deviceSecret;

  Json toJson() => {
    if (password != null) 'password': password!,
    if (afterCode != null) 'afterCode': afterCode!,
    'deviceSecret': deviceSecret,
  };
}

final class AdminVideo {
  const AdminVideo({required this.sources});

  factory AdminVideo.fromJson(Json json) => AdminVideo(
    sources: switch (json['sources']) {
      final v? => [
        for (final e in v as List) AdminVideoSource.fromJson(e as Json),
      ],
      _ => throw const FormatException('sources'),
    },
  );

  final List<AdminVideoSource> sources;

  Json toJson() => {
    'sources': [for (final e in sources) e.toJson()],
  };
}

final class AdminVideoSection {
  const AdminVideoSection({
    required this.id,
    required this.name_,
    required this.readers,
  });

  factory AdminVideoSection.fromJson(Json json) => AdminVideoSection(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    readers: switch (json['readers']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('readers'),
    },
  );

  final String id;
  final String name_;
  final List<String> readers;

  Json toJson() => {'id': id, 'name': name_, 'readers': readers};
}

final class AdminVideoSource {
  const AdminVideoSource({
    required this.id,
    required this.name_,
    required this.readers,
    required this.sections,
    this.folders,
  });

  factory AdminVideoSource.fromJson(Json json) => AdminVideoSource(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    readers: switch (json['readers']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('readers'),
    },
    sections: switch (json['sections']) {
      final v? => [
        for (final e in v as List) AdminVideoSection.fromJson(e as Json),
      ],
      _ => throw const FormatException('sections'),
    },
    folders: switch (json['folders']) {
      null => null,
      final v => PluginFolders.fromJson(v as Json),
    },
  );

  final String id;
  final String name_;
  final List<String> readers;
  final List<AdminVideoSection> sections;
  final PluginFolders? folders;

  Json toJson() => {
    'id': id,
    'name': name_,
    'readers': readers,
    'sections': [for (final e in sections) e.toJson()],
    if (folders != null) 'folders': folders!.toJson(),
  };
}

final class AgentActivity {
  const AgentActivity({
    required this.tool,
    this.bookId,
    required this.summary,
    required this.at,
  });

  factory AgentActivity.fromJson(Json json) => AgentActivity(
    tool: switch (json['tool']) {
      final v? => v as String,
      _ => throw const FormatException('tool'),
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    summary: switch (json['summary']) {
      final v? => v as String,
      _ => throw const FormatException('summary'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
  );

  final String tool;
  final String? bookId;
  final String summary;
  final int at;

  Json toJson() => {
    'tool': tool,
    if (bookId != null) 'bookId': bookId!,
    'summary': summary,
    'at': at,
  };
}

final class AgentApproval {
  const AgentApproval({required this.code, required this.expiresInDays});

  factory AgentApproval.fromJson(Json json) => AgentApproval(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    expiresInDays: switch (json['expiresInDays']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresInDays'),
    },
  );

  final String code;
  final int expiresInDays;

  Json toJson() => {'code': code, 'expiresInDays': expiresInDays};
}

final class AgentAsk {
  const AgentAsk({required this.name_});

  factory AgentAsk.fromJson(Json json) => AgentAsk(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
  );

  final String name_;

  Json toJson() => {'name': name_};
}

final class AgentCode {
  const AgentCode({required this.code});

  factory AgentCode.fromJson(Json json) => AgentCode(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
  );

  final String code;

  Json toJson() => {'code': code};
}

final class AgentDownloadApproval {
  const AgentDownloadApproval({required this.approved, required this.terms});

  factory AgentDownloadApproval.fromJson(Json json) => AgentDownloadApproval(
    approved: switch (json['approved']) {
      final v? => v as bool,
      _ => throw const FormatException('approved'),
    },
    terms: switch (json['terms']) {
      final v? => v as String,
      _ => throw const FormatException('terms'),
    },
  );

  final bool approved;
  final String terms;

  Json toJson() => {'approved': approved, 'terms': terms};
}

final class AgentExchange {
  const AgentExchange({required this.proof});

  factory AgentExchange.fromJson(Json json) => AgentExchange(
    proof: switch (json['proof']) {
      final v? => v as String,
      _ => throw const FormatException('proof'),
    },
  );

  final String proof;

  Json toJson() => {'proof': proof};
}

final class AgentImage {
  const AgentImage({
    required this.digest,
    required this.version,
    required this.revision,
    required this.programSha256,
    required this.verified,
  });

  factory AgentImage.fromJson(Json json) => AgentImage(
    digest: switch (json['digest']) {
      final v? => v as String,
      _ => throw const FormatException('digest'),
    },
    version: switch (json['version']) {
      null => null,
      final v => v as String,
    },
    revision: switch (json['revision']) {
      null => null,
      final v => v as String,
    },
    programSha256: switch (json['programSha256']) {
      null => null,
      final v => v as String,
    },
    verified: switch (json['verified']) {
      final v? => v as bool,
      _ => throw const FormatException('verified'),
    },
  );

  final String digest;
  final String? version;
  final String? revision;
  final String? programSha256;
  final bool verified;

  Json toJson() => {
    'digest': digest,
    'version': version == null ? null : version!,
    'revision': revision == null ? null : revision!,
    'programSha256': programSha256 == null ? null : programSha256!,
    'verified': verified,
  };
}

final class AgentOffer {
  const AgentOffer({
    required this.id,
    required this.code,
    required this.proof,
    required this.expiresAt,
  });

  factory AgentOffer.fromJson(Json json) => AgentOffer(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    proof: switch (json['proof']) {
      final v? => v as String,
      _ => throw const FormatException('proof'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
  );

  final String id;
  final String code;
  final String proof;
  final int expiresAt;

  Json toJson() => {
    'id': id,
    'code': code,
    'proof': proof,
    'expiresAt': expiresAt,
  };
}

enum AgentRecipeOrigin {
  bundled('bundled'),
  wordperch('wordperch'),
  owner('owner'),
  plugin('plugin');

  const AgentRecipeOrigin(this.wire);
  final String wire;

  static AgentRecipeOrigin fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AgentRecipeOrigin: $value'),
  );

  String toJson() => wire;
}

final class AgentRecipe {
  const AgentRecipe({
    required this.id,
    required this.name_,
    required this.version,
    required this.revision,
    required this.origin,
    required this.reviewed,
    this.notice,
    required this.signedBy,
    required this.vendor,
    required this.terms,
    required this.approved,
    required this.approvedAt,
    required this.sources,
    required this.unavailable,
    required this.checkedAt,
    required this.problem,
  });

  factory AgentRecipe.fromJson(Json json) => AgentRecipe(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    origin: switch (json['origin']) {
      final v? => AgentRecipeOrigin.fromJson(v),
      _ => throw const FormatException('origin'),
    },
    reviewed: switch (json['reviewed']) {
      final v? => v as bool,
      _ => throw const FormatException('reviewed'),
    },
    notice: switch (json['notice']) {
      null => null,
      final v => v as String,
    },
    signedBy: switch (json['signedBy']) {
      null => null,
      final v => v as String,
    },
    vendor: switch (json['vendor']) {
      final v? => v as String,
      _ => throw const FormatException('vendor'),
    },
    terms: switch (json['terms']) {
      final v? => v as String,
      _ => throw const FormatException('terms'),
    },
    approved: switch (json['approved']) {
      final v? => v as bool,
      _ => throw const FormatException('approved'),
    },
    approvedAt: switch (json['approvedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    sources: switch (json['sources']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('sources'),
    },
    unavailable: switch (json['unavailable']) {
      null => null,
      final v => v as String,
    },
    checkedAt: switch (json['checkedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String name_;
  final String version;
  final int revision;
  final AgentRecipeOrigin origin;
  final bool reviewed;
  final String? notice;
  final String? signedBy;
  final String vendor;
  final String terms;
  final bool approved;
  final int? approvedAt;
  final List<String> sources;
  final String? unavailable;
  final int? checkedAt;
  final String? problem;

  Json toJson() => {
    'id': id,
    'name': name_,
    'version': version,
    'revision': revision,
    'origin': origin.toJson(),
    'reviewed': reviewed,
    if (notice != null) 'notice': notice!,
    'signedBy': signedBy == null ? null : signedBy!,
    'vendor': vendor,
    'terms': terms,
    'approved': approved,
    'approvedAt': approvedAt == null ? null : approvedAt!,
    'sources': sources,
    'unavailable': unavailable == null ? null : unavailable!,
    'checkedAt': checkedAt == null ? null : checkedAt!,
    'problem': problem == null ? null : problem!,
  };
}

final class AgentRecipeProblem {
  const AgentRecipeProblem({required this.code, required this.message});

  factory AgentRecipeProblem.fromJson(Json json) => AgentRecipeProblem(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    message: switch (json['message']) {
      final v? => v as String,
      _ => throw const FormatException('message'),
    },
  );

  final String code;
  final String message;

  Json toJson() => {'code': code, 'message': message};
}

final class AgentRecipeRegistry {
  const AgentRecipeRegistry({required this.address, required this.keyIds});

  factory AgentRecipeRegistry.fromJson(Json json) => AgentRecipeRegistry(
    address: switch (json['address']) {
      final v? => v as String,
      _ => throw const FormatException('address'),
    },
    keyIds: switch (json['keyIds']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('keyIds'),
    },
  );

  final String address;
  final List<String> keyIds;

  Json toJson() => {'address': address, 'keyIds': keyIds};
}

final class AgentRecipeRegistryInput {
  const AgentRecipeRegistryInput({
    required this.address,
    required this.publicKeys,
  });

  factory AgentRecipeRegistryInput.fromJson(Json json) =>
      AgentRecipeRegistryInput(
        address: switch (json['address']) {
          final v? => v as String,
          _ => throw const FormatException('address'),
        },
        publicKeys: switch (json['publicKeys']) {
          final v? => [for (final e in v as List) e as String],
          _ => throw const FormatException('publicKeys'),
        },
      );

  final String address;
  final List<String> publicKeys;

  Json toJson() => {'address': address, 'publicKeys': publicKeys};
}

final class AgentRecipes {
  const AgentRecipes({required this.registry, required this.programs});

  factory AgentRecipes.fromJson(Json json) => AgentRecipes(
    registry: switch (json['registry']) {
      null => null,
      final v => AgentRecipeRegistry.fromJson(v as Json),
    },
    programs: switch (json['programs']) {
      final v? => [for (final e in v as List) AgentRecipe.fromJson(e as Json)],
      _ => throw const FormatException('programs'),
    },
  );

  final AgentRecipeRegistry? registry;
  final List<AgentRecipe> programs;

  Json toJson() => {
    'registry': registry == null ? null : registry!.toJson(),
    'programs': [for (final e in programs) e.toJson()],
  };
}

final class AgentRequest {
  const AgentRequest({
    required this.id,
    required this.name_,
    required this.expiresAt,
  });

  factory AgentRequest.fromJson(Json json) => AgentRequest(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
  );

  final String id;
  final String name_;
  final int expiresAt;

  Json toJson() => {'id': id, 'name': name_, 'expiresAt': expiresAt};
}

enum AgentRunKind {
  status('status'),
  signIn('sign_in'),
  signOut('sign_out'),
  explain('explain'),
  other('other'),
  credentials('credentials');

  const AgentRunKind(this.wire);
  final String wire;

  static AgentRunKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AgentRunKind: $value'),
  );

  String toJson() => wire;
}

enum AgentRunOutcome {
  running('running'),
  completed('completed'),
  failed('failed'),
  stopped('stopped'),
  refused('refused'),
  discarded('discarded');

  const AgentRunOutcome(this.wire);
  final String wire;

  static AgentRunOutcome fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AgentRunOutcome: $value'),
  );

  String toJson() => wire;
}

final class AgentRun {
  const AgentRun({
    required this.kind,
    required this.startedAt,
    required this.seconds,
    required this.outcome,
    required this.reason,
  });

  factory AgentRun.fromJson(Json json) => AgentRun(
    kind: switch (json['kind']) {
      final v? => AgentRunKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    startedAt: switch (json['startedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('startedAt'),
    },
    seconds: switch (json['seconds']) {
      null => null,
      final v => (v as num).toInt(),
    },
    outcome: switch (json['outcome']) {
      final v? => AgentRunOutcome.fromJson(v),
      _ => throw const FormatException('outcome'),
    },
    reason: switch (json['reason']) {
      null => null,
      final v => v as String,
    },
  );

  final AgentRunKind kind;
  final int startedAt;
  final int? seconds;
  final AgentRunOutcome outcome;
  final String? reason;

  Json toJson() => {
    'kind': kind.toJson(),
    'startedAt': startedAt,
    'seconds': seconds == null ? null : seconds!,
    'outcome': outcome.toJson(),
    'reason': reason == null ? null : reason!,
  };
}

enum AgentRuntimeStatusUpdates {
  daily('daily'),
  manual('manual');

  const AgentRuntimeStatusUpdates(this.wire);
  final String wire;

  static AgentRuntimeStatusUpdates fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown AgentRuntimeStatusUpdates: $value'),
  );

  String toJson() => wire;
}

final class AgentRuntimeStatus {
  const AgentRuntimeStatus({
    required this.engine,
    required this.warning,
    required this.unavailable,
    required this.harnesses,
    this.updates,
    this.egress,
    this.recipes,
  });

  factory AgentRuntimeStatus.fromJson(Json json) => AgentRuntimeStatus(
    engine: switch (json['engine']) {
      null => null,
      final v => ContainerEngine.fromJson(v as Json),
    },
    warning: switch (json['warning']) {
      null => null,
      final v => v as String,
    },
    unavailable: switch (json['unavailable']) {
      null => null,
      final v => v as String,
    },
    harnesses: switch (json['harnesses']) {
      final v? => [
        for (final e in v as List) HarnessReadiness.fromJson(e as Json),
      ],
      _ => throw const FormatException('harnesses'),
    },
    updates: switch (json['updates']) {
      null => null,
      final v => AgentRuntimeStatusUpdates.fromJson(v),
    },
    egress: switch (json['egress']) {
      null => null,
      final v => [for (final e in v as List) EgressView.fromJson(e as Json)],
    },
    recipes: switch (json['recipes']) {
      null => null,
      final v => AgentRecipes.fromJson(v as Json),
    },
  );

  final ContainerEngine? engine;
  final String? warning;
  final String? unavailable;
  final List<HarnessReadiness> harnesses;
  final AgentRuntimeStatusUpdates? updates;
  final List<EgressView>? egress;
  final AgentRecipes? recipes;

  Json toJson() => {
    'engine': engine == null ? null : engine!.toJson(),
    'warning': warning == null ? null : warning!,
    'unavailable': unavailable == null ? null : unavailable!,
    'harnesses': [for (final e in harnesses) e.toJson()],
    if (updates != null) 'updates': updates!.toJson(),
    if (egress != null) 'egress': [for (final e in egress!) e.toJson()],
    if (recipes != null) 'recipes': recipes!.toJson(),
  };
}

final class AgentToken {
  const AgentToken({
    required this.id,
    required this.label,
    required this.hint,
    required this.allowChanges,
    required this.createdAt,
    this.lastUsedAt,
    this.revokedAt,
    this.changes = 0,
    this.recent,
  });

  factory AgentToken.fromJson(Json json) => AgentToken(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    hint: switch (json['hint']) {
      final v? => v as String,
      _ => throw const FormatException('hint'),
    },
    allowChanges: switch (json['allowChanges']) {
      final v? => v as bool,
      _ => throw const FormatException('allowChanges'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    lastUsedAt: switch (json['lastUsedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    revokedAt: switch (json['revokedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    changes: switch (json['changes']) {
      null => 0,
      final v => (v as num).toInt(),
    },
    recent: switch (json['recent']) {
      null => null,
      final v => [for (final e in v as List) AgentActivity.fromJson(e as Json)],
    },
  );

  final String id;
  final String label;
  final String hint;
  final bool allowChanges;
  final int createdAt;
  final int? lastUsedAt;
  final int? revokedAt;
  final int changes;
  final List<AgentActivity>? recent;

  Json toJson() => {
    'id': id,
    'label': label,
    'hint': hint,
    'allowChanges': allowChanges,
    'createdAt': createdAt,
    if (lastUsedAt != null) 'lastUsedAt': lastUsedAt!,
    if (revokedAt != null) 'revokedAt': revokedAt!,
    'changes': changes,
    if (recent != null) 'recent': [for (final e in recent!) e.toJson()],
  };
}

final class AgentTokenChange {
  const AgentTokenChange({required this.allowChanges});

  factory AgentTokenChange.fromJson(Json json) => AgentTokenChange(
    allowChanges: switch (json['allowChanges']) {
      final v? => v as bool,
      _ => throw const FormatException('allowChanges'),
    },
  );

  final bool allowChanges;

  Json toJson() => {'allowChanges': allowChanges};
}

final class AgentTokenCreated {
  const AgentTokenCreated({required this.token, required this.secret});

  factory AgentTokenCreated.fromJson(Json json) => AgentTokenCreated(
    token: switch (json['token']) {
      final v? => AgentToken.fromJson(v as Json),
      _ => throw const FormatException('token'),
    },
    secret: switch (json['secret']) {
      final v? => v as String,
      _ => throw const FormatException('secret'),
    },
  );

  final AgentToken token;
  final String secret;

  Json toJson() => {'token': token.toJson(), 'secret': secret};
}

final class AgentTokenInput {
  const AgentTokenInput({required this.label, this.allowChanges = false});

  factory AgentTokenInput.fromJson(Json json) => AgentTokenInput(
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    allowChanges: switch (json['allowChanges']) {
      null => false,
      final v => v as bool,
    },
  );

  final String label;
  final bool allowChanges;

  Json toJson() => {'label': label, 'allowChanges': allowChanges};
}

final class AgentTokenList {
  const AgentTokenList({required this.tokens});

  factory AgentTokenList.fromJson(Json json) => AgentTokenList(
    tokens: switch (json['tokens']) {
      final v? => [for (final e in v as List) AgentToken.fromJson(e as Json)],
      _ => throw const FormatException('tokens'),
    },
  );

  final List<AgentToken> tokens;

  Json toJson() => {
    'tokens': [for (final e in tokens) e.toJson()],
  };
}

enum AiAccountState {
  signedOut('signed_out'),
  connected('connected'),
  otherAccount('other_account');

  const AiAccountState(this.wire);
  final String wire;

  static AiAccountState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiAccountState: $value'),
  );

  String toJson() => wire;
}

final class AiAccount {
  const AiAccount({required this.provider, required this.state});

  factory AiAccount.fromJson(Json json) => AiAccount(
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    state: switch (json['state']) {
      final v? => AiAccountState.fromJson(v),
      _ => throw const FormatException('state'),
    },
  );

  final String provider;
  final AiAccountState state;

  Json toJson() => {'provider': provider, 'state': state.toJson()};
}

final class AiAction {
  const AiAction({
    required this.id,
    required this.contract,
    required this.title,
    required this.preview,
    required this.confirmLabel,
    this.state = 'proposed',
    this.undoUntil,
    this.result,
  });

  factory AiAction.fromJson(Json json) => AiAction(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    contract: switch (json['contract']) {
      final v? => v as String,
      _ => throw const FormatException('contract'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    preview: switch (json['preview']) {
      final v? => v as String,
      _ => throw const FormatException('preview'),
    },
    confirmLabel: switch (json['confirmLabel']) {
      final v? => v as String,
      _ => throw const FormatException('confirmLabel'),
    },
    state: switch (json['state']) {
      null => 'proposed',
      final v => v as String,
    },
    undoUntil: switch (json['undoUntil']) {
      null => null,
      final v => (v as num).toInt(),
    },
    result: switch (json['result']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String contract;
  final String title;
  final String preview;
  final String confirmLabel;
  final String state;
  final int? undoUntil;
  final String? result;

  Json toJson() => {
    'id': id,
    'contract': contract,
    'title': title,
    'preview': preview,
    'confirmLabel': confirmLabel,
    'state': state,
    if (undoUntil != null) 'undoUntil': undoUntil!,
    if (result != null) 'result': result!,
  };
}

final class AiAgreement {
  const AiAgreement({required this.version, this.adult});

  factory AiAgreement.fromJson(Json json) => AiAgreement(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    adult: switch (json['adult']) {
      null => null,
      final v => v as bool,
    },
  );

  final String version;
  final bool? adult;

  Json toJson() => {'version': version, if (adult != null) 'adult': adult!};
}

final class AiAnswer {
  const AiAnswer({required this.version, required this.choice});

  factory AiAnswer.fromJson(Json json) => AiAnswer(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    choice: switch (json['choice']) {
      final v? => v as bool,
      _ => throw const FormatException('choice'),
    },
  );

  final String version;
  final bool choice;

  Json toJson() => {'version': version, 'choice': choice};
}

final class AiBookSpace {
  const AiBookSpace({
    required this.book,
    required this.title,
    required this.ai,
    required this.chats,
    required this.chatCount,
    required this.laterChats,
    required this.archivedChats,
    required this.known,
    required this.laterKnown,
    required this.notes,
    required this.highlights,
    required this.cardsDue,
    required this.hasRecap,
    required this.hasQuiz,
  });

  factory AiBookSpace.fromJson(Json json) => AiBookSpace(
    book: switch (json['book']) {
      final v? => v as String,
      _ => throw const FormatException('book'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    ai: switch (json['ai']) {
      final v? => v as bool,
      _ => throw const FormatException('ai'),
    },
    chats: switch (json['chats']) {
      final v? => [for (final e in v as List) AiThread.fromJson(e as Json)],
      _ => throw const FormatException('chats'),
    },
    chatCount: switch (json['chatCount']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('chatCount'),
    },
    laterChats: switch (json['laterChats']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('laterChats'),
    },
    archivedChats: switch (json['archivedChats']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('archivedChats'),
    },
    known: switch (json['known']) {
      final v? => [for (final e in v as List) AiKnown.fromJson(e as Json)],
      _ => throw const FormatException('known'),
    },
    laterKnown: switch (json['laterKnown']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('laterKnown'),
    },
    notes: switch (json['notes']) {
      final v? => AiSpaceNotes.fromJson(v as Json),
      _ => throw const FormatException('notes'),
    },
    highlights: switch (json['highlights']) {
      final v? => AiSpaceNotes.fromJson(v as Json),
      _ => throw const FormatException('highlights'),
    },
    cardsDue: switch (json['cardsDue']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('cardsDue'),
    },
    hasRecap: switch (json['hasRecap']) {
      final v? => v as bool,
      _ => throw const FormatException('hasRecap'),
    },
    hasQuiz: switch (json['hasQuiz']) {
      final v? => v as bool,
      _ => throw const FormatException('hasQuiz'),
    },
  );

  final String book;
  final String title;
  final bool ai;
  final List<AiThread> chats;
  final int chatCount;
  final int laterChats;
  final int archivedChats;
  final List<AiKnown> known;
  final int laterKnown;
  final AiSpaceNotes notes;
  final AiSpaceNotes highlights;
  final int cardsDue;
  final bool hasRecap;
  final bool hasQuiz;

  Json toJson() => {
    'book': book,
    'title': title,
    'ai': ai,
    'chats': [for (final e in chats) e.toJson()],
    'chatCount': chatCount,
    'laterChats': laterChats,
    'archivedChats': archivedChats,
    'known': [for (final e in known) e.toJson()],
    'laterKnown': laterKnown,
    'notes': notes.toJson(),
    'highlights': highlights.toJson(),
    'cardsDue': cardsDue,
    'hasRecap': hasRecap,
    'hasQuiz': hasQuiz,
  };
}

final class AiCode {
  const AiCode({required this.code});

  factory AiCode.fromJson(Json json) => AiCode(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
  );

  final String code;

  Json toJson() => {'code': code};
}

enum AiConnectionState {
  signedOut('signed_out'),
  connected('connected'),
  needsSignIn('needs_sign_in'),
  otherAccount('other_account'),
  unavailable('unavailable'),
  notForYou('not_for_you');

  const AiConnectionState(this.wire);
  final String wire;

  static AiConnectionState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiConnectionState: $value'),
  );

  String toJson() => wire;
}

enum AiConnectionMethod {
  deviceCode('device_code'),
  pasteCode('paste_code'),
  apiKey('api_key');

  const AiConnectionMethod(this.wire);
  final String wire;

  static AiConnectionMethod fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiConnectionMethod: $value'),
  );

  String toJson() => wire;
}

final class AiConnection {
  const AiConnection({
    required this.provider,
    required this.label,
    required this.domain,
    required this.state,
    this.method,
    this.lastUsedAt,
    this.credential,
    this.tasks,
    this.cost,
    this.dataHandling,
    this.reason,
    this.harness,
    this.monogram,
    this.disclosure,
    this.question,
  });

  factory AiConnection.fromJson(Json json) => AiConnection(
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    domain: switch (json['domain']) {
      final v? => v as String,
      _ => throw const FormatException('domain'),
    },
    state: switch (json['state']) {
      final v? => AiConnectionState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    method: switch (json['method']) {
      null => null,
      final v => AiConnectionMethod.fromJson(v),
    },
    lastUsedAt: switch (json['lastUsedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    credential: switch (json['credential']) {
      null => null,
      final v => v as String,
    },
    tasks: switch (json['tasks']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    cost: switch (json['cost']) {
      null => null,
      final v => v as String,
    },
    dataHandling: switch (json['dataHandling']) {
      null => null,
      final v => v as String,
    },
    reason: switch (json['reason']) {
      null => null,
      final v => v as String,
    },
    harness: switch (json['harness']) {
      null => null,
      final v => v as String,
    },
    monogram: switch (json['monogram']) {
      null => null,
      final v => v as String,
    },
    disclosure: switch (json['disclosure']) {
      null => null,
      final v => AiDisclosure.fromJson(v as Json),
    },
    question: switch (json['question']) {
      null => null,
      final v => AiQuestion.fromJson(v as Json),
    },
  );

  final String provider;
  final String label;
  final String domain;
  final AiConnectionState state;
  final AiConnectionMethod? method;
  final int? lastUsedAt;
  final String? credential;
  final List<String>? tasks;
  final String? cost;
  final String? dataHandling;
  final String? reason;
  final String? harness;
  final String? monogram;
  final AiDisclosure? disclosure;
  final AiQuestion? question;

  Json toJson() => {
    'provider': provider,
    'label': label,
    'domain': domain,
    'state': state.toJson(),
    if (method != null) 'method': method!.toJson(),
    if (lastUsedAt != null) 'lastUsedAt': lastUsedAt!,
    if (credential != null) 'credential': credential!,
    if (tasks != null) 'tasks': tasks!,
    if (cost != null) 'cost': cost!,
    if (dataHandling != null) 'dataHandling': dataHandling!,
    if (reason != null) 'reason': reason!,
    if (harness != null) 'harness': harness!,
    if (monogram != null) 'monogram': monogram!,
    if (disclosure != null) 'disclosure': disclosure!.toJson(),
    if (question != null) 'question': question!.toJson(),
  };
}

final class AiConnections {
  const AiConnections({required this.connections, required this.signInHere});

  factory AiConnections.fromJson(Json json) => AiConnections(
    connections: switch (json['connections']) {
      final v? => [for (final e in v as List) AiConnection.fromJson(e as Json)],
      _ => throw const FormatException('connections'),
    },
    signInHere: switch (json['signInHere']) {
      final v? => v as bool,
      _ => throw const FormatException('signInHere'),
    },
  );

  final List<AiConnection> connections;
  final bool signInHere;

  Json toJson() => {
    'connections': [for (final e in connections) e.toJson()],
    'signInHere': signInHere,
  };
}

final class AiContext {
  const AiContext({
    required this.kind,
    required this.label,
    this.book,
    this.upToChapter,
    this.quote,
    this.locator,
  });

  factory AiContext.fromJson(Json json) => AiContext(
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    upToChapter: switch (json['upToChapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    quote: switch (json['quote']) {
      null => null,
      final v => v as String,
    },
    locator: switch (json['locator']) {
      null => null,
      final v => v as String,
    },
  );

  final String kind;
  final String label;
  final String? book;
  final int? upToChapter;
  final String? quote;
  final String? locator;

  Json toJson() => {
    'kind': kind,
    'label': label,
    if (book != null) 'book': book!,
    if (upToChapter != null) 'upToChapter': upToChapter!,
    if (quote != null) 'quote': quote!,
    if (locator != null) 'locator': locator!,
  };
}

final class AiDisclosure {
  const AiDisclosure({
    required this.version,
    required this.adultsOnly,
    required this.points,
    this.manage,
    required this.agreed,
  });

  factory AiDisclosure.fromJson(Json json) => AiDisclosure(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    adultsOnly: switch (json['adultsOnly']) {
      final v? => v as bool,
      _ => throw const FormatException('adultsOnly'),
    },
    points: switch (json['points']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('points'),
    },
    manage: switch (json['manage']) {
      null => null,
      final v => v as String,
    },
    agreed: switch (json['agreed']) {
      final v? => v as bool,
      _ => throw const FormatException('agreed'),
    },
  );

  final String version;
  final bool adultsOnly;
  final List<String> points;
  final String? manage;
  final bool agreed;

  Json toJson() => {
    'version': version,
    'adultsOnly': adultsOnly,
    'points': points,
    if (manage != null) 'manage': manage!,
    'agreed': agreed,
  };
}

final class AiDisconnected {
  const AiDisconnected({required this.provider, required this.removed});

  factory AiDisconnected.fromJson(Json json) => AiDisconnected(
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    removed: switch (json['removed']) {
      final v? => v as bool,
      _ => throw const FormatException('removed'),
    },
  );

  final String provider;
  final bool removed;

  Json toJson() => {'provider': provider, 'removed': removed};
}

final class AiHandoff {
  const AiHandoff({required this.reference, required this.expiresAt});

  factory AiHandoff.fromJson(Json json) => AiHandoff(
    reference: switch (json['reference']) {
      final v? => v as String,
      _ => throw const FormatException('reference'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
  );

  final String reference;
  final int expiresAt;

  Json toJson() => {'reference': reference, 'expiresAt': expiresAt};
}

final class AiHandoffRedeem {
  const AiHandoffRedeem({required this.reference});

  factory AiHandoffRedeem.fromJson(Json json) => AiHandoffRedeem(
    reference: switch (json['reference']) {
      final v? => v as String,
      _ => throw const FormatException('reference'),
    },
  );

  final String reference;

  Json toJson() => {'reference': reference};
}

final class AiKnown {
  const AiKnown({
    required this.id,
    required this.text,
    required this.kind,
    required this.byReader,
    required this.createdAt,
    required this.updatedAt,
    required this.sources,
  });

  factory AiKnown.fromJson(Json json) => AiKnown(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    byReader: switch (json['byReader']) {
      final v? => v as bool,
      _ => throw const FormatException('byReader'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
    sources: switch (json['sources']) {
      final v? => [
        for (final e in v as List) AiKnownSource.fromJson(e as Json),
      ],
      _ => throw const FormatException('sources'),
    },
  );

  final String id;
  final String text;
  final String kind;
  final bool byReader;
  final int createdAt;
  final int updatedAt;
  final List<AiKnownSource> sources;

  Json toJson() => {
    'id': id,
    'text': text,
    'kind': kind,
    'byReader': byReader,
    'createdAt': createdAt,
    'updatedAt': updatedAt,
    'sources': [for (final e in sources) e.toJson()],
  };
}

final class AiKnownChange {
  const AiKnownChange({required this.text});

  factory AiKnownChange.fromJson(Json json) => AiKnownChange(
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
  );

  final String text;

  Json toJson() => {'text': text};
}

final class AiKnownSource {
  const AiKnownSource({
    required this.thread,
    required this.message,
    required this.title,
  });

  factory AiKnownSource.fromJson(Json json) => AiKnownSource(
    thread: switch (json['thread']) {
      final v? => v as String,
      _ => throw const FormatException('thread'),
    },
    message: switch (json['message']) {
      final v? => v as String,
      _ => throw const FormatException('message'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
  );

  final String thread;
  final String message;
  final String title;

  Json toJson() => {'thread': thread, 'message': message, 'title': title};
}

enum AiMessageRole {
  reader('reader'),
  assistant('assistant');

  const AiMessageRole(this.wire);
  final String wire;

  static AiMessageRole fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiMessageRole: $value'),
  );

  String toJson() => wire;
}

final class AiMessage {
  const AiMessage({
    required this.id,
    required this.thread,
    required this.role,
    this.parts,
    this.context,
    this.task,
    this.provider,
    this.sent,
    this.elapsedMs,
    this.scope,
    required this.createdAt,
  });

  factory AiMessage.fromJson(Json json) => AiMessage(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    thread: switch (json['thread']) {
      final v? => v as String,
      _ => throw const FormatException('thread'),
    },
    role: switch (json['role']) {
      final v? => AiMessageRole.fromJson(v),
      _ => throw const FormatException('role'),
    },
    parts: switch (json['parts']) {
      null => null,
      final v => [for (final e in v as List) AiPart.fromJson(e as Json)],
    },
    context: switch (json['context']) {
      null => null,
      final v => [for (final e in v as List) AiContext.fromJson(e as Json)],
    },
    task: switch (json['task']) {
      null => null,
      final v => v as String,
    },
    provider: switch (json['provider']) {
      null => null,
      final v => AiTaskProvider.fromJson(v as Json),
    },
    sent: switch (json['sent']) {
      null => null,
      final v => AiSent.fromJson(v as Json),
    },
    elapsedMs: switch (json['elapsedMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    scope: switch (json['scope']) {
      null => null,
      final v => AiScope.fromJson(v as Json),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
  );

  final String id;
  final String thread;
  final AiMessageRole role;
  final List<AiPart>? parts;
  final List<AiContext>? context;
  final String? task;
  final AiTaskProvider? provider;
  final AiSent? sent;
  final int? elapsedMs;
  final AiScope? scope;
  final int createdAt;

  Json toJson() => {
    'id': id,
    'thread': thread,
    'role': role.toJson(),
    if (parts != null) 'parts': [for (final e in parts!) e.toJson()],
    if (context != null) 'context': [for (final e in context!) e.toJson()],
    if (task != null) 'task': task!,
    if (provider != null) 'provider': provider!.toJson(),
    if (sent != null) 'sent': sent!.toJson(),
    if (elapsedMs != null) 'elapsedMs': elapsedMs!,
    if (scope != null) 'scope': scope!.toJson(),
    'createdAt': createdAt,
  };
}

final class AiModel {
  const AiModel({
    required this.id,
    required this.label,
    this.hint,
    this.description,
    this.context,
    this.reasoning = false,
    this.tools = false,
    this.vision = false,
    this.free = false,
    this.price,
    this.section,
  });

  factory AiModel.fromJson(Json json) => AiModel(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    hint: switch (json['hint']) {
      null => null,
      final v => v as String,
    },
    description: switch (json['description']) {
      null => null,
      final v => v as String,
    },
    context: switch (json['context']) {
      null => null,
      final v => (v as num).toInt(),
    },
    reasoning: switch (json['reasoning']) {
      null => false,
      final v => v as bool,
    },
    tools: switch (json['tools']) {
      null => false,
      final v => v as bool,
    },
    vision: switch (json['vision']) {
      null => false,
      final v => v as bool,
    },
    free: switch (json['free']) {
      null => false,
      final v => v as bool,
    },
    price: switch (json['price']) {
      null => null,
      final v => v as String,
    },
    section: switch (json['section']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String label;
  final String? hint;
  final String? description;
  final int? context;
  final bool reasoning;
  final bool tools;
  final bool vision;
  final bool free;
  final String? price;
  final String? section;

  Json toJson() => {
    'id': id,
    'label': label,
    if (hint != null) 'hint': hint!,
    if (description != null) 'description': description!,
    if (context != null) 'context': context!,
    'reasoning': reasoning,
    'tools': tools,
    'vision': vision,
    'free': free,
    if (price != null) 'price': price!,
    if (section != null) 'section': section!,
  };
}

final class AiModelAccount {
  const AiModelAccount({
    required this.id,
    required this.provider,
    required this.label,
    required this.monogram,
    this.account,
    required this.costLine,
    required this.privacyLine,
    this.free = false,
    this.byUse = false,
    this.models,
  });

  factory AiModelAccount.fromJson(Json json) => AiModelAccount(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    monogram: switch (json['monogram']) {
      final v? => v as String,
      _ => throw const FormatException('monogram'),
    },
    account: switch (json['account']) {
      null => null,
      final v => v as String,
    },
    costLine: switch (json['costLine']) {
      final v? => v as String,
      _ => throw const FormatException('costLine'),
    },
    privacyLine: switch (json['privacyLine']) {
      final v? => v as String,
      _ => throw const FormatException('privacyLine'),
    },
    free: switch (json['free']) {
      null => false,
      final v => v as bool,
    },
    byUse: switch (json['byUse']) {
      null => false,
      final v => v as bool,
    },
    models: switch (json['models']) {
      null => null,
      final v => [for (final e in v as List) AiModel.fromJson(e as Json)],
    },
  );

  final String id;
  final String provider;
  final String label;
  final String monogram;
  final String? account;
  final String costLine;
  final String privacyLine;
  final bool free;
  final bool byUse;
  final List<AiModel>? models;

  Json toJson() => {
    'id': id,
    'provider': provider,
    'label': label,
    'monogram': monogram,
    if (account != null) 'account': account!,
    'costLine': costLine,
    'privacyLine': privacyLine,
    'free': free,
    'byUse': byUse,
    if (models != null) 'models': [for (final e in models!) e.toJson()],
  };
}

final class AiModelChoice {
  const AiModelChoice({required this.account, this.model});

  factory AiModelChoice.fromJson(Json json) => AiModelChoice(
    account: switch (json['account']) {
      final v? => v as String,
      _ => throw const FormatException('account'),
    },
    model: switch (json['model']) {
      null => null,
      final v => v as String,
    },
  );

  final String account;
  final String? model;

  Json toJson() => {'account': account, if (model != null) 'model': model!};
}

final class AiModelFavorites {
  const AiModelFavorites({this.favorites});

  factory AiModelFavorites.fromJson(Json json) => AiModelFavorites(
    favorites: switch (json['favorites']) {
      null => null,
      final v => [for (final e in v as List) AiModelChoice.fromJson(e as Json)],
    },
  );

  final List<AiModelChoice>? favorites;

  Json toJson() => {
    if (favorites != null)
      'favorites': [for (final e in favorites!) e.toJson()],
  };
}

final class AiModels {
  const AiModels({this.accounts, this.defaults, this.favorites, this.recent});

  factory AiModels.fromJson(Json json) => AiModels(
    accounts: switch (json['accounts']) {
      null => null,
      final v => [
        for (final e in v as List) AiModelAccount.fromJson(e as Json),
      ],
    },
    defaults: switch (json['defaults']) {
      null => null,
      final v => {
        for (final e in (v as Map).entries)
          e.key as String: AiModelChoice.fromJson(e.value as Json),
      },
    },
    favorites: switch (json['favorites']) {
      null => null,
      final v => [for (final e in v as List) AiModelChoice.fromJson(e as Json)],
    },
    recent: switch (json['recent']) {
      null => null,
      final v => [for (final e in v as List) AiModelChoice.fromJson(e as Json)],
    },
  );

  final List<AiModelAccount>? accounts;
  final Map<String, AiModelChoice>? defaults;
  final List<AiModelChoice>? favorites;
  final List<AiModelChoice>? recent;

  Json toJson() => {
    if (accounts != null) 'accounts': [for (final e in accounts!) e.toJson()],
    if (defaults != null)
      'defaults': {for (final e in defaults!.entries) e.key: e.value.toJson()},
    if (favorites != null)
      'favorites': [for (final e in favorites!) e.toJson()],
    if (recent != null) 'recent': [for (final e in recent!) e.toJson()],
  };
}

enum AiPartType {
  text('text'),
  citation('citation'),
  openui('openui'),
  action('action'),
  followups('followups'),
  card('card'),
  problem('problem'),
  reasoning('reasoning'),
  toolCall('tool_call');

  const AiPartType(this.wire);
  final String wire;

  static AiPartType fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiPartType: $value'),
  );

  String toJson() => wire;
}

enum AiPartState {
  streaming('streaming'),
  done('done'),
  running('running'),
  failed('failed'),
  refused('refused');

  const AiPartState(this.wire);
  final String wire;

  static AiPartState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiPartState: $value'),
  );

  String toJson() => wire;
}

enum AiPartSource {
  raw('raw'),
  summary('summary');

  const AiPartSource(this.wire);
  final String wire;

  static AiPartSource fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiPartSource: $value'),
  );

  String toJson() => wire;
}

final class AiPart {
  const AiPart({
    required this.type,
    this.text,
    this.label,
    this.chapter,
    this.quote,
    this.href,
    this.start,
    this.end,
    this.seconds,
    this.state,
    this.source,
    this.startedAt,
    this.callId,
    this.tool,
    this.input,
    this.result,
    this.count,
    this.chars,
    this.n,
    this.chapterTitle,
    this.before,
    this.after,
    this.origin,
    this.thread,
    this.messageId,
    this.program,
    this.components,
    this.action,
    this.items,
    this.kind,
    this.data,
    this.code,
    this.message,
    this.retryable,
  });

  factory AiPart.fromJson(Json json) => AiPart(
    type: switch (json['type']) {
      final v? => AiPartType.fromJson(v),
      _ => throw const FormatException('type'),
    },
    text: switch (json['text']) {
      null => null,
      final v => v as String,
    },
    label: switch (json['label']) {
      null => null,
      final v => v as String,
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    quote: switch (json['quote']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    start: switch (json['start']) {
      null => null,
      final v => (v as num).toInt(),
    },
    end: switch (json['end']) {
      null => null,
      final v => (v as num).toInt(),
    },
    seconds: switch (json['seconds']) {
      null => null,
      final v => (v as num).toInt(),
    },
    state: switch (json['state']) {
      null => null,
      final v => AiPartState.fromJson(v),
    },
    source: switch (json['source']) {
      null => null,
      final v => AiPartSource.fromJson(v),
    },
    startedAt: switch (json['startedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    callId: switch (json['callId']) {
      null => null,
      final v => v as String,
    },
    tool: switch (json['tool']) {
      null => null,
      final v => v as String,
    },
    input: switch (json['input']) {
      null => null,
      final v => v as String,
    },
    result: switch (json['result']) {
      null => null,
      final v => v as String,
    },
    count: switch (json['count']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chars: switch (json['chars']) {
      null => null,
      final v => (v as num).toInt(),
    },
    n: switch (json['n']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapterTitle: switch (json['chapterTitle']) {
      null => null,
      final v => v as String,
    },
    before: switch (json['before']) {
      null => null,
      final v => v as String,
    },
    after: switch (json['after']) {
      null => null,
      final v => v as String,
    },
    origin: switch (json['origin']) {
      null => null,
      final v => v as String,
    },
    thread: switch (json['thread']) {
      null => null,
      final v => v as String,
    },
    messageId: switch (json['messageId']) {
      null => null,
      final v => v as String,
    },
    program: switch (json['program']) {
      null => null,
      final v => v as String,
    },
    components: switch (json['components']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    action: switch (json['action']) {
      null => null,
      final v => AiAction.fromJson(v as Json),
    },
    items: switch (json['items']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    kind: switch (json['kind']) {
      null => null,
      final v => v as String,
    },
    data: switch (json['data']) {
      null => null,
      final v => v as Object,
    },
    code: switch (json['code']) {
      null => null,
      final v => v as String,
    },
    message: switch (json['message']) {
      null => null,
      final v => v as String,
    },
    retryable: switch (json['retryable']) {
      null => null,
      final v => v as bool,
    },
  );

  final AiPartType type;
  final String? text;
  final String? label;
  final int? chapter;
  final String? quote;
  final String? href;
  final int? start;
  final int? end;
  final int? seconds;
  final AiPartState? state;
  final AiPartSource? source;
  final int? startedAt;
  final String? callId;
  final String? tool;
  final String? input;
  final String? result;
  final int? count;
  final int? chars;
  final int? n;
  final String? chapterTitle;
  final String? before;
  final String? after;
  final String? origin;
  final String? thread;
  final String? messageId;
  final String? program;
  final List<String>? components;
  final AiAction? action;
  final List<String>? items;
  final String? kind;
  final Object? data;
  final String? code;
  final String? message;
  final bool? retryable;

  Json toJson() => {
    'type': type.toJson(),
    if (text != null) 'text': text!,
    if (label != null) 'label': label!,
    if (chapter != null) 'chapter': chapter!,
    if (quote != null) 'quote': quote!,
    if (href != null) 'href': href!,
    if (start != null) 'start': start!,
    if (end != null) 'end': end!,
    if (seconds != null) 'seconds': seconds!,
    if (state != null) 'state': state!.toJson(),
    if (source != null) 'source': source!.toJson(),
    if (startedAt != null) 'startedAt': startedAt!,
    if (callId != null) 'callId': callId!,
    if (tool != null) 'tool': tool!,
    if (input != null) 'input': input!,
    if (result != null) 'result': result!,
    if (count != null) 'count': count!,
    if (chars != null) 'chars': chars!,
    if (n != null) 'n': n!,
    if (chapterTitle != null) 'chapterTitle': chapterTitle!,
    if (before != null) 'before': before!,
    if (after != null) 'after': after!,
    if (origin != null) 'origin': origin!,
    if (thread != null) 'thread': thread!,
    if (messageId != null) 'messageId': messageId!,
    if (program != null) 'program': program!,
    if (components != null) 'components': components!,
    if (action != null) 'action': action!.toJson(),
    if (items != null) 'items': items!,
    if (kind != null) 'kind': kind!,
    if (data != null) 'data': data!,
    if (code != null) 'code': code!,
    if (message != null) 'message': message!,
    if (retryable != null) 'retryable': retryable!,
  };
}

final class AiPlanUse {
  const AiPlanUse({required this.used, this.resetsAt});

  factory AiPlanUse.fromJson(Json json) => AiPlanUse(
    used: switch (json['used']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('used'),
    },
    resetsAt: switch (json['resetsAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int used;
  final int? resetsAt;

  Json toJson() => {'used': used, if (resetsAt != null) 'resetsAt': resetsAt!};
}

enum AiQuestionState {
  waiting('waiting'),
  given('given'),
  passed('passed'),
  elsewhere('elsewhere');

  const AiQuestionState(this.wire);
  final String wire;

  static AiQuestionState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiQuestionState: $value'),
  );

  String toJson() => wire;
}

final class AiQuestion {
  const AiQuestion({
    required this.version,
    required this.vendor,
    required this.points,
    required this.links,
    required this.label,
    required this.about,
    required this.reach,
    required this.state,
    this.choice,
  });

  factory AiQuestion.fromJson(Json json) => AiQuestion(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    vendor: switch (json['vendor']) {
      final v? => v as String,
      _ => throw const FormatException('vendor'),
    },
    points: switch (json['points']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('points'),
    },
    links: switch (json['links']) {
      final v? => [
        for (final e in v as List) AiQuestionLink.fromJson(e as Json),
      ],
      _ => throw const FormatException('links'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    about: switch (json['about']) {
      final v? => v as String,
      _ => throw const FormatException('about'),
    },
    reach: switch (json['reach']) {
      final v? => v as String,
      _ => throw const FormatException('reach'),
    },
    state: switch (json['state']) {
      final v? => AiQuestionState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    choice: switch (json['choice']) {
      null => null,
      final v => v as bool,
    },
  );

  final String version;
  final String vendor;
  final List<String> points;
  final List<AiQuestionLink> links;
  final String label;
  final String about;
  final String reach;
  final AiQuestionState state;
  final bool? choice;

  Json toJson() => {
    'version': version,
    'vendor': vendor,
    'points': points,
    'links': [for (final e in links) e.toJson()],
    'label': label,
    'about': about,
    'reach': reach,
    'state': state.toJson(),
    if (choice != null) 'choice': choice!,
  };
}

final class AiQuestionLink {
  const AiQuestionLink({required this.label, required this.address});

  factory AiQuestionLink.fromJson(Json json) => AiQuestionLink(
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    address: switch (json['address']) {
      final v? => v as String,
      _ => throw const FormatException('address'),
    },
  );

  final String label;
  final String address;

  Json toJson() => {'label': label, 'address': address};
}

final class AiQueue {
  const AiQueue({required this.position, required this.reason, this.afterTask});

  factory AiQueue.fromJson(Json json) => AiQueue(
    position: switch (json['position']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('position'),
    },
    reason: switch (json['reason']) {
      final v? => v as String,
      _ => throw const FormatException('reason'),
    },
    afterTask: switch (json['afterTask']) {
      null => null,
      final v => v as String,
    },
  );

  final int position;
  final String reason;
  final String? afterTask;

  Json toJson() => {
    'position': position,
    'reason': reason,
    if (afterTask != null) 'afterTask': afterTask!,
  };
}

final class AiReadEntry {
  const AiReadEntry({
    required this.at,
    required this.feature,
    this.bookId,
    required this.title,
    required this.read,
    required this.why,
  });

  factory AiReadEntry.fromJson(Json json) => AiReadEntry(
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    feature: switch (json['feature']) {
      final v? => v as String,
      _ => throw const FormatException('feature'),
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    read: switch (json['read']) {
      final v? => v as String,
      _ => throw const FormatException('read'),
    },
    why: switch (json['why']) {
      final v? => v as String,
      _ => throw const FormatException('why'),
    },
  );

  final int at;
  final String feature;
  final String? bookId;
  final String title;
  final String read;
  final String why;

  Json toJson() => {
    'at': at,
    'feature': feature,
    if (bookId != null) 'bookId': bookId!,
    'title': title,
    'read': read,
    'why': why,
  };
}

final class AiReadLog {
  const AiReadLog({required this.entries});

  factory AiReadLog.fromJson(Json json) => AiReadLog(
    entries: switch (json['entries']) {
      final v? => [for (final e in v as List) AiReadEntry.fromJson(e as Json)],
      _ => throw const FormatException('entries'),
    },
  );

  final List<AiReadEntry> entries;

  Json toJson() => {
    'entries': [for (final e in entries) e.toJson()],
  };
}

enum AiRefusalReason {
  bookPrivate('book_private'),
  quota('quota'),
  consent('consent'),
  busy('busy'),
  other('other');

  const AiRefusalReason(this.wire);
  final String wire;

  static AiRefusalReason fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiRefusalReason: $value'),
  );

  String toJson() => wire;
}

final class AiRefusal {
  const AiRefusal({
    required this.reason,
    required this.code,
    required this.message,
    this.book,
    this.used,
    this.limit,
  });

  factory AiRefusal.fromJson(Json json) => AiRefusal(
    reason: switch (json['reason']) {
      final v? => AiRefusalReason.fromJson(v),
      _ => throw const FormatException('reason'),
    },
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    message: switch (json['message']) {
      final v? => v as String,
      _ => throw const FormatException('message'),
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    used: switch (json['used']) {
      null => null,
      final v => (v as num).toInt(),
    },
    limit: switch (json['limit']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final AiRefusalReason reason;
  final String code;
  final String message;
  final String? book;
  final int? used;
  final int? limit;

  Json toJson() => {
    'reason': reason.toJson(),
    'code': code,
    'message': message,
    if (book != null) 'book': book!,
    if (used != null) 'used': used!,
    if (limit != null) 'limit': limit!,
  };
}

final class AiScope {
  const AiScope({this.upToChapter});

  factory AiScope.fromJson(Json json) => AiScope(
    upToChapter: switch (json['upToChapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int? upToChapter;

  Json toJson() => {if (upToChapter != null) 'upToChapter': upToChapter!};
}

final class AiSend {
  const AiSend({
    required this.text,
    required this.operationId,
    this.context,
    this.choice,
  });

  factory AiSend.fromJson(Json json) => AiSend(
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    context: switch (json['context']) {
      null => null,
      final v => [for (final e in v as List) AiContext.fromJson(e as Json)],
    },
    choice: switch (json['choice']) {
      null => null,
      final v => AiModelChoice.fromJson(v as Json),
    },
  );

  final String text;
  final String operationId;
  final List<AiContext>? context;
  final AiModelChoice? choice;

  Json toJson() => {
    'text': text,
    'operationId': operationId,
    if (context != null) 'context': [for (final e in context!) e.toJson()],
    if (choice != null) 'choice': choice!.toJson(),
  };
}

final class AiSendResult {
  const AiSendResult({
    required this.message,
    required this.thread,
    required this.task,
  });

  factory AiSendResult.fromJson(Json json) => AiSendResult(
    message: switch (json['message']) {
      final v? => AiMessage.fromJson(v as Json),
      _ => throw const FormatException('message'),
    },
    thread: switch (json['thread']) {
      final v? => AiThread.fromJson(v as Json),
      _ => throw const FormatException('thread'),
    },
    task: switch (json['task']) {
      final v? => v as String,
      _ => throw const FormatException('task'),
    },
  );

  final AiMessage message;
  final AiThread thread;
  final String task;

  Json toJson() => {
    'message': message.toJson(),
    'thread': thread.toJson(),
    'task': task,
  };
}

final class AiSent {
  const AiSent({this.passages, this.notes, required this.destination});

  factory AiSent.fromJson(Json json) => AiSent(
    passages: switch (json['passages']) {
      null => null,
      final v => (v as num).toInt(),
    },
    notes: switch (json['notes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    destination: switch (json['destination']) {
      final v? => v as String,
      _ => throw const FormatException('destination'),
    },
  );

  final int? passages;
  final int? notes;
  final String destination;

  Json toJson() => {
    if (passages != null) 'passages': passages!,
    if (notes != null) 'notes': notes!,
    'destination': destination,
  };
}

enum AiSignInProgressState {
  waiting('waiting'),
  connected('connected'),
  refused('refused'),
  expired('expired'),
  cancelled('cancelled');

  const AiSignInProgressState(this.wire);
  final String wire;

  static AiSignInProgressState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown AiSignInProgressState: $value'),
  );

  String toJson() => wire;
}

final class AiSignInProgress {
  const AiSignInProgress({required this.provider, required this.state});

  factory AiSignInProgress.fromJson(Json json) => AiSignInProgress(
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    state: switch (json['state']) {
      final v? => AiSignInProgressState.fromJson(v),
      _ => throw const FormatException('state'),
    },
  );

  final String provider;
  final AiSignInProgressState state;

  Json toJson() => {'provider': provider, 'state': state.toJson()};
}

final class AiSignInStarted {
  const AiSignInStarted({
    required this.flow,
    required this.authorizeUrl,
    required this.domain,
    required this.expiresAt,
    this.userCode,
  });

  factory AiSignInStarted.fromJson(Json json) => AiSignInStarted(
    flow: switch (json['flow']) {
      final v? => v as String,
      _ => throw const FormatException('flow'),
    },
    authorizeUrl: switch (json['authorizeUrl']) {
      final v? => v as String,
      _ => throw const FormatException('authorizeUrl'),
    },
    domain: switch (json['domain']) {
      final v? => v as String,
      _ => throw const FormatException('domain'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
    userCode: switch (json['userCode']) {
      null => null,
      final v => v as String,
    },
  );

  final String flow;
  final String authorizeUrl;
  final String domain;
  final int expiresAt;
  final String? userCode;

  Json toJson() => {
    'flow': flow,
    'authorizeUrl': authorizeUrl,
    'domain': domain,
    'expiresAt': expiresAt,
    if (userCode != null) 'userCode': userCode!,
  };
}

final class AiSpaceNote {
  const AiSpaceNote({
    required this.id,
    required this.quote,
    required this.text,
    this.chapter,
    required this.href,
    required this.start,
    required this.end,
    required this.updatedAt,
  });

  factory AiSpaceNote.fromJson(Json json) => AiSpaceNote(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
  );

  final String id;
  final String quote;
  final String text;
  final int? chapter;
  final String href;
  final int start;
  final int end;
  final int updatedAt;

  Json toJson() => {
    'id': id,
    'quote': quote,
    'text': text,
    if (chapter != null) 'chapter': chapter!,
    'href': href,
    'start': start,
    'end': end,
    'updatedAt': updatedAt,
  };
}

final class AiSpaceNotes {
  const AiSpaceNotes({required this.count, required this.newest});

  factory AiSpaceNotes.fromJson(Json json) => AiSpaceNotes(
    count: switch (json['count']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('count'),
    },
    newest: switch (json['newest']) {
      final v? => [for (final e in v as List) AiSpaceNote.fromJson(e as Json)],
      _ => throw const FormatException('newest'),
    },
  );

  final int count;
  final List<AiSpaceNote> newest;

  Json toJson() => {
    'count': count,
    'newest': [for (final e in newest) e.toJson()],
  };
}

enum AiStepKind {
  waiting('waiting'),
  finding('finding'),
  reading('reading'),
  checkingNotes('checking_notes'),
  sending('sending'),
  writing('writing'),
  listening('listening'),
  speaking('speaking'),
  saving('saving'),
  other('other');

  const AiStepKind(this.wire);
  final String wire;

  static AiStepKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiStepKind: $value'),
  );

  String toJson() => wire;
}

final class AiStep {
  const AiStep({
    required this.kind,
    required this.label,
    required this.at,
    this.endedAt,
    this.doneLabel,
    this.count,
  });

  factory AiStep.fromJson(Json json) => AiStep(
    kind: switch (json['kind']) {
      final v? => AiStepKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    endedAt: switch (json['endedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    doneLabel: switch (json['doneLabel']) {
      null => null,
      final v => v as String,
    },
    count: switch (json['count']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final AiStepKind kind;
  final String label;
  final int at;
  final int? endedAt;
  final String? doneLabel;
  final int? count;

  Json toJson() => {
    'kind': kind.toJson(),
    'label': label,
    'at': at,
    if (endedAt != null) 'endedAt': endedAt!,
    if (doneLabel != null) 'doneLabel': doneLabel!,
    if (count != null) 'count': count!,
  };
}

enum AiTaskKind {
  ask('ask'),
  explain('explain'),
  recap('recap'),
  quiz('quiz'),
  compare('compare'),
  word('word'),
  describe('describe'),
  talk('talk'),
  prepareBooks('prepare_books'),
  homeEdition('home_edition'),
  studyPrompt('study_prompt'),
  tidy('tidy'),
  preview('preview'),
  other('other');

  const AiTaskKind(this.wire);
  final String wire;

  static AiTaskKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiTaskKind: $value'),
  );

  String toJson() => wire;
}

enum AiTaskStatus {
  queued('queued'),
  running('running'),
  done('done'),
  stopped('stopped'),
  failed('failed'),
  refused('refused');

  const AiTaskStatus(this.wire);
  final String wire;

  static AiTaskStatus fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiTaskStatus: $value'),
  );

  String toJson() => wire;
}

enum AiTaskOrigin {
  reader('reader'),
  background('background'),
  preview('preview');

  const AiTaskOrigin(this.wire);
  final String wire;

  static AiTaskOrigin fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiTaskOrigin: $value'),
  );

  String toJson() => wire;
}

enum AiTaskStoppedBy {
  reader('reader'),
  owner('owner');

  const AiTaskStoppedBy(this.wire);
  final String wire;

  static AiTaskStoppedBy fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiTaskStoppedBy: $value'),
  );

  String toJson() => wire;
}

final class AiTask {
  const AiTask({
    required this.id,
    required this.kind,
    required this.status,
    this.origin,
    required this.title,
    this.book,
    this.bookTitle,
    this.thread,
    this.message,
    this.provider,
    this.steps,
    required this.startedAt,
    this.finishedAt,
    this.problem,
    this.error,
    this.refusal,
    this.stoppedBy,
    this.cancellable = false,
    this.mode,
    this.queue,
    this.sent,
    this.retryable = false,
    this.summary,
  });

  factory AiTask.fromJson(Json json) => AiTask(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => AiTaskKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    status: switch (json['status']) {
      final v? => AiTaskStatus.fromJson(v),
      _ => throw const FormatException('status'),
    },
    origin: switch (json['origin']) {
      null => null,
      final v => AiTaskOrigin.fromJson(v),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    bookTitle: switch (json['bookTitle']) {
      null => null,
      final v => v as String,
    },
    thread: switch (json['thread']) {
      null => null,
      final v => v as String,
    },
    message: switch (json['message']) {
      null => null,
      final v => v as String,
    },
    provider: switch (json['provider']) {
      null => null,
      final v => AiTaskProvider.fromJson(v as Json),
    },
    steps: switch (json['steps']) {
      null => null,
      final v => [for (final e in v as List) AiStep.fromJson(e as Json)],
    },
    startedAt: switch (json['startedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('startedAt'),
    },
    finishedAt: switch (json['finishedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => v as String,
    },
    error: switch (json['error']) {
      null => null,
      final v => AiTaskError.fromJson(v as Json),
    },
    refusal: switch (json['refusal']) {
      null => null,
      final v => AiRefusal.fromJson(v as Json),
    },
    stoppedBy: switch (json['stoppedBy']) {
      null => null,
      final v => AiTaskStoppedBy.fromJson(v),
    },
    cancellable: switch (json['cancellable']) {
      null => false,
      final v => v as bool,
    },
    mode: switch (json['mode']) {
      null => null,
      final v => v as String,
    },
    queue: switch (json['queue']) {
      null => null,
      final v => AiQueue.fromJson(v as Json),
    },
    sent: switch (json['sent']) {
      null => null,
      final v => AiSent.fromJson(v as Json),
    },
    retryable: switch (json['retryable']) {
      null => false,
      final v => v as bool,
    },
    summary: switch (json['summary']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final AiTaskKind kind;
  final AiTaskStatus status;
  final AiTaskOrigin? origin;
  final String title;
  final String? book;
  final String? bookTitle;
  final String? thread;
  final String? message;
  final AiTaskProvider? provider;
  final List<AiStep>? steps;
  final int startedAt;
  final int? finishedAt;
  final String? problem;
  final AiTaskError? error;
  final AiRefusal? refusal;
  final AiTaskStoppedBy? stoppedBy;
  final bool cancellable;
  final String? mode;
  final AiQueue? queue;
  final AiSent? sent;
  final bool retryable;
  final String? summary;

  Json toJson() => {
    'id': id,
    'kind': kind.toJson(),
    'status': status.toJson(),
    if (origin != null) 'origin': origin!.toJson(),
    'title': title,
    if (book != null) 'book': book!,
    if (bookTitle != null) 'bookTitle': bookTitle!,
    if (thread != null) 'thread': thread!,
    if (message != null) 'message': message!,
    if (provider != null) 'provider': provider!.toJson(),
    if (steps != null) 'steps': [for (final e in steps!) e.toJson()],
    'startedAt': startedAt,
    if (finishedAt != null) 'finishedAt': finishedAt!,
    if (problem != null) 'problem': problem!,
    if (error != null) 'error': error!.toJson(),
    if (refusal != null) 'refusal': refusal!.toJson(),
    if (stoppedBy != null) 'stoppedBy': stoppedBy!.toJson(),
    'cancellable': cancellable,
    if (mode != null) 'mode': mode!,
    if (queue != null) 'queue': queue!.toJson(),
    if (sent != null) 'sent': sent!.toJson(),
    'retryable': retryable,
    if (summary != null) 'summary': summary!,
  };
}

final class AiTaskError {
  const AiTaskError({required this.code, required this.message});

  factory AiTaskError.fromJson(Json json) => AiTaskError(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    message: switch (json['message']) {
      final v? => v as String,
      _ => throw const FormatException('message'),
    },
  );

  final String code;
  final String message;

  Json toJson() => {'code': code, 'message': message};
}

enum AiTaskEventType {
  snapshot('snapshot'),
  task('task'),
  step('step'),
  text('text'),
  reasoning('reasoning'),
  tool('tool'),
  ping('ping'),
  changed('changed'),
  thread('thread'),
  message('message'),
  space('space'),
  notebook('notebook');

  const AiTaskEventType(this.wire);
  final String wire;

  static AiTaskEventType fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiTaskEventType: $value'),
  );

  String toJson() => wire;
}

enum AiTaskEventSource {
  raw('raw'),
  summary('summary');

  const AiTaskEventSource(this.wire);
  final String wire;

  static AiTaskEventSource fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiTaskEventSource: $value'),
  );

  String toJson() => wire;
}

final class AiTaskEvent {
  const AiTaskEvent({
    required this.type,
    this.tasks,
    this.task,
    this.id,
    this.step,
    this.delta,
    this.source,
    this.call,
    this.thread,
    this.message,
    this.book,
    this.page,
    this.revision,
    this.change,
    this.mark,
  });

  factory AiTaskEvent.fromJson(Json json) => AiTaskEvent(
    type: switch (json['type']) {
      final v? => AiTaskEventType.fromJson(v),
      _ => throw const FormatException('type'),
    },
    tasks: switch (json['tasks']) {
      null => null,
      final v => [for (final e in v as List) AiTask.fromJson(e as Json)],
    },
    task: switch (json['task']) {
      null => null,
      final v => AiTask.fromJson(v as Json),
    },
    id: switch (json['id']) {
      null => null,
      final v => v as String,
    },
    step: switch (json['step']) {
      null => null,
      final v => AiStep.fromJson(v as Json),
    },
    delta: switch (json['delta']) {
      null => null,
      final v => v as String,
    },
    source: switch (json['source']) {
      null => null,
      final v => AiTaskEventSource.fromJson(v),
    },
    call: switch (json['call']) {
      null => null,
      final v => AiToolCall.fromJson(v as Json),
    },
    thread: switch (json['thread']) {
      null => null,
      final v => AiThread.fromJson(v as Json),
    },
    message: switch (json['message']) {
      null => null,
      final v => AiMessage.fromJson(v as Json),
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    page: switch (json['page']) {
      null => null,
      final v => v as String,
    },
    revision: switch (json['revision']) {
      null => null,
      final v => (v as num).toInt(),
    },
    change: switch (json['change']) {
      null => null,
      final v => v as String,
    },
    mark: switch (json['mark']) {
      null => null,
      final v => v as String,
    },
  );

  final AiTaskEventType type;
  final List<AiTask>? tasks;
  final AiTask? task;
  final String? id;
  final AiStep? step;
  final String? delta;
  final AiTaskEventSource? source;
  final AiToolCall? call;
  final AiThread? thread;
  final AiMessage? message;
  final String? book;
  final String? page;
  final int? revision;
  final String? change;
  final String? mark;

  Json toJson() => {
    'type': type.toJson(),
    if (tasks != null) 'tasks': [for (final e in tasks!) e.toJson()],
    if (task != null) 'task': task!.toJson(),
    if (id != null) 'id': id!,
    if (step != null) 'step': step!.toJson(),
    if (delta != null) 'delta': delta!,
    if (source != null) 'source': source!.toJson(),
    if (call != null) 'call': call!.toJson(),
    if (thread != null) 'thread': thread!.toJson(),
    if (message != null) 'message': message!.toJson(),
    if (book != null) 'book': book!,
    if (page != null) 'page': page!,
    if (revision != null) 'revision': revision!,
    if (change != null) 'change': change!,
    if (mark != null) 'mark': mark!,
  };
}

final class AiTaskProvider {
  const AiTaskProvider({
    required this.id,
    required this.label,
    required this.monogram,
    this.account,
    this.model,
    this.via,
    this.free = false,
    this.plan,
  });

  factory AiTaskProvider.fromJson(Json json) => AiTaskProvider(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    monogram: switch (json['monogram']) {
      final v? => v as String,
      _ => throw const FormatException('monogram'),
    },
    account: switch (json['account']) {
      null => null,
      final v => v as String,
    },
    model: switch (json['model']) {
      null => null,
      final v => v as String,
    },
    via: switch (json['via']) {
      null => null,
      final v => v as String,
    },
    free: switch (json['free']) {
      null => false,
      final v => v as bool,
    },
    plan: switch (json['plan']) {
      null => null,
      final v => AiPlanUse.fromJson(v as Json),
    },
  );

  final String id;
  final String label;
  final String monogram;
  final String? account;
  final String? model;
  final String? via;
  final bool free;
  final AiPlanUse? plan;

  Json toJson() => {
    'id': id,
    'label': label,
    'monogram': monogram,
    if (account != null) 'account': account!,
    if (model != null) 'model': model!,
    if (via != null) 'via': via!,
    'free': free,
    if (plan != null) 'plan': plan!.toJson(),
  };
}

final class AiTasks {
  const AiTasks({this.running, this.recent});

  factory AiTasks.fromJson(Json json) => AiTasks(
    running: switch (json['running']) {
      null => null,
      final v => [for (final e in v as List) AiTask.fromJson(e as Json)],
    },
    recent: switch (json['recent']) {
      null => null,
      final v => [for (final e in v as List) AiTask.fromJson(e as Json)],
    },
  );

  final List<AiTask>? running;
  final List<AiTask>? recent;

  Json toJson() => {
    if (running != null) 'running': [for (final e in running!) e.toJson()],
    if (recent != null) 'recent': [for (final e in recent!) e.toJson()],
  };
}

final class AiThread {
  const AiThread({
    required this.id,
    required this.title,
    required this.mode,
    this.book,
    this.bookTitle,
    this.pinned = false,
    this.archived = false,
    this.choice,
    required this.createdAt,
    required this.updatedAt,
    this.preview,
    this.liveTask,
    this.messages = 0,
    this.later = false,
    this.match,
  });

  factory AiThread.fromJson(Json json) => AiThread(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    mode: switch (json['mode']) {
      final v? => v as String,
      _ => throw const FormatException('mode'),
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    bookTitle: switch (json['bookTitle']) {
      null => null,
      final v => v as String,
    },
    pinned: switch (json['pinned']) {
      null => false,
      final v => v as bool,
    },
    archived: switch (json['archived']) {
      null => false,
      final v => v as bool,
    },
    choice: switch (json['choice']) {
      null => null,
      final v => AiModelChoice.fromJson(v as Json),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
    preview: switch (json['preview']) {
      null => null,
      final v => v as String,
    },
    liveTask: switch (json['liveTask']) {
      null => null,
      final v => v as String,
    },
    messages: switch (json['messages']) {
      null => 0,
      final v => (v as num).toInt(),
    },
    later: switch (json['later']) {
      null => false,
      final v => v as bool,
    },
    match: switch (json['match']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String title;
  final String mode;
  final String? book;
  final String? bookTitle;
  final bool pinned;
  final bool archived;
  final AiModelChoice? choice;
  final int createdAt;
  final int updatedAt;
  final String? preview;
  final String? liveTask;
  final int messages;
  final bool later;
  final String? match;

  Json toJson() => {
    'id': id,
    'title': title,
    'mode': mode,
    if (book != null) 'book': book!,
    if (bookTitle != null) 'bookTitle': bookTitle!,
    'pinned': pinned,
    'archived': archived,
    if (choice != null) 'choice': choice!.toJson(),
    'createdAt': createdAt,
    'updatedAt': updatedAt,
    if (preview != null) 'preview': preview!,
    if (liveTask != null) 'liveTask': liveTask!,
    'messages': messages,
    'later': later,
    if (match != null) 'match': match!,
  };
}

final class AiThreadChange {
  const AiThreadChange({this.title, this.pinned, this.archived, this.choice});

  factory AiThreadChange.fromJson(Json json) => AiThreadChange(
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    pinned: switch (json['pinned']) {
      null => null,
      final v => v as bool,
    },
    archived: switch (json['archived']) {
      null => null,
      final v => v as bool,
    },
    choice: switch (json['choice']) {
      null => null,
      final v => AiModelChoice.fromJson(v as Json),
    },
  );

  final String? title;
  final bool? pinned;
  final bool? archived;
  final AiModelChoice? choice;

  Json toJson() => {
    if (title != null) 'title': title!,
    if (pinned != null) 'pinned': pinned!,
    if (archived != null) 'archived': archived!,
    if (choice != null) 'choice': choice!.toJson(),
  };
}

final class AiThreadPage {
  const AiThreadPage({required this.thread, required this.messages});

  factory AiThreadPage.fromJson(Json json) => AiThreadPage(
    thread: switch (json['thread']) {
      final v? => AiThread.fromJson(v as Json),
      _ => throw const FormatException('thread'),
    },
    messages: switch (json['messages']) {
      final v? => [for (final e in v as List) AiMessage.fromJson(e as Json)],
      _ => throw const FormatException('messages'),
    },
  );

  final AiThread thread;
  final List<AiMessage> messages;

  Json toJson() => {
    'thread': thread.toJson(),
    'messages': [for (final e in messages) e.toJson()],
  };
}

final class AiThreads {
  const AiThreads({this.threads});

  factory AiThreads.fromJson(Json json) => AiThreads(
    threads: switch (json['threads']) {
      null => null,
      final v => [for (final e in v as List) AiThread.fromJson(e as Json)],
    },
  );

  final List<AiThread>? threads;

  Json toJson() => {
    if (threads != null) 'threads': [for (final e in threads!) e.toJson()],
  };
}

enum AiToolCallState {
  streaming('streaming'),
  done('done'),
  running('running'),
  failed('failed'),
  refused('refused');

  const AiToolCallState(this.wire);
  final String wire;

  static AiToolCallState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AiToolCallState: $value'),
  );

  String toJson() => wire;
}

final class AiToolCall {
  const AiToolCall({
    required this.callId,
    required this.tool,
    required this.label,
    this.input,
    this.state,
    this.result,
    this.count,
    this.chars,
    this.seconds,
  });

  factory AiToolCall.fromJson(Json json) => AiToolCall(
    callId: switch (json['callId']) {
      final v? => v as String,
      _ => throw const FormatException('callId'),
    },
    tool: switch (json['tool']) {
      final v? => v as String,
      _ => throw const FormatException('tool'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    input: switch (json['input']) {
      null => null,
      final v => v as String,
    },
    state: switch (json['state']) {
      null => null,
      final v => AiToolCallState.fromJson(v),
    },
    result: switch (json['result']) {
      null => null,
      final v => v as String,
    },
    count: switch (json['count']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chars: switch (json['chars']) {
      null => null,
      final v => (v as num).toInt(),
    },
    seconds: switch (json['seconds']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String callId;
  final String tool;
  final String label;
  final String? input;
  final AiToolCallState? state;
  final String? result;
  final int? count;
  final int? chars;
  final int? seconds;

  Json toJson() => {
    'callId': callId,
    'tool': tool,
    'label': label,
    if (input != null) 'input': input!,
    if (state != null) 'state': state!.toJson(),
    if (result != null) 'result': result!,
    if (count != null) 'count': count!,
    if (chars != null) 'chars': chars!,
    if (seconds != null) 'seconds': seconds!,
  };
}

final class ApiKey {
  const ApiKey({
    required this.id,
    required this.label,
    required this.hint,
    required this.scopes,
    this.libraries,
    required this.createdAt,
    this.expiresAt,
    this.lastUsedAt,
    this.revokedAt,
    this.expired = false,
    this.uses = 0,
    this.recent,
  });

  factory ApiKey.fromJson(Json json) => ApiKey(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    hint: switch (json['hint']) {
      final v? => v as String,
      _ => throw const FormatException('hint'),
    },
    scopes: switch (json['scopes']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('scopes'),
    },
    libraries: switch (json['libraries']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    expiresAt: switch (json['expiresAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    lastUsedAt: switch (json['lastUsedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    revokedAt: switch (json['revokedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    expired: switch (json['expired']) {
      null => false,
      final v => v as bool,
    },
    uses: switch (json['uses']) {
      null => 0,
      final v => (v as num).toInt(),
    },
    recent: switch (json['recent']) {
      null => null,
      final v => [for (final e in v as List) ApiKeyUse.fromJson(e as Json)],
    },
  );

  final String id;
  final String label;
  final String hint;
  final List<String> scopes;
  final List<String>? libraries;
  final int createdAt;
  final int? expiresAt;
  final int? lastUsedAt;
  final int? revokedAt;
  final bool expired;
  final int uses;
  final List<ApiKeyUse>? recent;

  Json toJson() => {
    'id': id,
    'label': label,
    'hint': hint,
    'scopes': scopes,
    if (libraries != null) 'libraries': libraries!,
    'createdAt': createdAt,
    if (expiresAt != null) 'expiresAt': expiresAt!,
    if (lastUsedAt != null) 'lastUsedAt': lastUsedAt!,
    if (revokedAt != null) 'revokedAt': revokedAt!,
    'expired': expired,
    'uses': uses,
    if (recent != null) 'recent': [for (final e in recent!) e.toJson()],
  };
}

final class ApiKeyCreated {
  const ApiKeyCreated({required this.key, required this.secret});

  factory ApiKeyCreated.fromJson(Json json) => ApiKeyCreated(
    key: switch (json['key']) {
      final v? => ApiKey.fromJson(v as Json),
      _ => throw const FormatException('key'),
    },
    secret: switch (json['secret']) {
      final v? => v as String,
      _ => throw const FormatException('secret'),
    },
  );

  final ApiKey key;
  final String secret;

  Json toJson() => {'key': key.toJson(), 'secret': secret};
}

enum ApiKeyInputScopesItem {
  libraryRead('library:read'),
  notesRead('notes:read'),
  notesWrite('notes:write'),
  progressRead('progress:read'),
  admin('admin');

  const ApiKeyInputScopesItem(this.wire);
  final String wire;

  static ApiKeyInputScopesItem fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown ApiKeyInputScopesItem: $value'),
  );

  String toJson() => wire;
}

final class ApiKeyInput {
  const ApiKeyInput({
    required this.label,
    required this.scopes,
    this.libraries,
    this.expiresInDays,
  });

  factory ApiKeyInput.fromJson(Json json) => ApiKeyInput(
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    scopes: switch (json['scopes']) {
      final v? => [
        for (final e in v as List) ApiKeyInputScopesItem.fromJson(e),
      ],
      _ => throw const FormatException('scopes'),
    },
    libraries: switch (json['libraries']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    expiresInDays: switch (json['expiresInDays']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String label;
  final List<ApiKeyInputScopesItem> scopes;
  final List<String>? libraries;
  final int? expiresInDays;

  Json toJson() => {
    'label': label,
    'scopes': [for (final e in scopes) e.toJson()],
    if (libraries != null) 'libraries': libraries!,
    if (expiresInDays != null) 'expiresInDays': expiresInDays!,
  };
}

final class ApiKeyLibrary {
  const ApiKeyLibrary({required this.id, required this.name_});

  factory ApiKeyLibrary.fromJson(Json json) => ApiKeyLibrary(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
  );

  final String id;
  final String name_;

  Json toJson() => {'id': id, 'name': name_};
}

final class ApiKeyList {
  const ApiKeyList({required this.keys, this.libraries});

  factory ApiKeyList.fromJson(Json json) => ApiKeyList(
    keys: switch (json['keys']) {
      final v? => [for (final e in v as List) ApiKey.fromJson(e as Json)],
      _ => throw const FormatException('keys'),
    },
    libraries: switch (json['libraries']) {
      null => null,
      final v => [for (final e in v as List) ApiKeyLibrary.fromJson(e as Json)],
    },
  );

  final List<ApiKey> keys;
  final List<ApiKeyLibrary>? libraries;

  Json toJson() => {
    'keys': [for (final e in keys) e.toJson()],
    if (libraries != null)
      'libraries': [for (final e in libraries!) e.toJson()],
  };
}

final class ApiKeyUse {
  const ApiKeyUse({
    required this.method,
    required this.path,
    required this.status,
    required this.at,
  });

  factory ApiKeyUse.fromJson(Json json) => ApiKeyUse(
    method: switch (json['method']) {
      final v? => v as String,
      _ => throw const FormatException('method'),
    },
    path: switch (json['path']) {
      final v? => v as String,
      _ => throw const FormatException('path'),
    },
    status: switch (json['status']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('status'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
  );

  final String method;
  final String path;
  final int status;
  final int at;

  Json toJson() => {'method': method, 'path': path, 'status': status, 'at': at};
}

final class Approval {
  const Approval({required this.permissions});

  factory Approval.fromJson(Json json) => Approval(
    permissions: switch (json['permissions']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('permissions'),
    },
  );

  final List<String> permissions;

  Json toJson() => {'permissions': permissions};
}

enum Arriving {
  loading('loading'),
  slow('slow'),
  failed('failed');

  const Arriving(this.wire);
  final String wire;

  static Arriving fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown Arriving: $value'),
  );

  String toJson() => wire;
}

final class AskAnswer {
  const AskAnswer({
    required this.question,
    this.bookTitle,
    this.upTo,
    required this.title,
    this.subtitle,
    this.facts,
    this.because,
    this.momentsLabel,
    this.moments,
    this.note,
    this.chapters,
    this.usedNote,
    this.followUps,
    this.components,
    this.openUi,
    this.written,
    this.empty,
    this.parts,
  });

  factory AskAnswer.fromJson(Json json) => AskAnswer(
    question: switch (json['question']) {
      final v? => v as String,
      _ => throw const FormatException('question'),
    },
    bookTitle: switch (json['bookTitle']) {
      null => null,
      final v => v as String,
    },
    upTo: switch (json['upTo']) {
      null => null,
      final v => (v as num).toInt(),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    subtitle: switch (json['subtitle']) {
      null => null,
      final v => v as String,
    },
    facts: switch (json['facts']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    because: switch (json['because']) {
      null => null,
      final v => v as String,
    },
    momentsLabel: switch (json['momentsLabel']) {
      null => null,
      final v => v as String,
    },
    moments: switch (json['moments']) {
      null => null,
      final v => [for (final e in v as List) AskMoment.fromJson(e as Json)],
    },
    note: switch (json['note']) {
      null => null,
      final v => AskNote.fromJson(v as Json),
    },
    chapters: switch (json['chapters']) {
      null => null,
      final v => [for (final e in v as List) (e as num).toInt()],
    },
    usedNote: switch (json['usedNote']) {
      null => null,
      final v => v as bool,
    },
    followUps: switch (json['followUps']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    components: switch (json['components']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    openUi: switch (json['openUi']) {
      null => null,
      final v => v as String,
    },
    written: switch (json['written']) {
      null => null,
      final v => v as bool,
    },
    empty: switch (json['empty']) {
      null => null,
      final v => v as String,
    },
    parts: switch (json['parts']) {
      null => null,
      final v => [for (final e in v as List) AskPart.fromJson(e as Json)],
    },
  );

  final String question;
  final String? bookTitle;
  final int? upTo;
  final String title;
  final String? subtitle;
  final List<String>? facts;
  final String? because;
  final String? momentsLabel;
  final List<AskMoment>? moments;
  final AskNote? note;
  final List<int>? chapters;
  final bool? usedNote;
  final List<String>? followUps;
  final List<String>? components;
  final String? openUi;
  final bool? written;
  final String? empty;
  final List<AskPart>? parts;

  Json toJson() => {
    'question': question,
    if (bookTitle != null) 'bookTitle': bookTitle!,
    if (upTo != null) 'upTo': upTo!,
    'title': title,
    if (subtitle != null) 'subtitle': subtitle!,
    if (facts != null) 'facts': facts!,
    if (because != null) 'because': because!,
    if (momentsLabel != null) 'momentsLabel': momentsLabel!,
    if (moments != null) 'moments': [for (final e in moments!) e.toJson()],
    if (note != null) 'note': note!.toJson(),
    if (chapters != null) 'chapters': chapters!,
    if (usedNote != null) 'usedNote': usedNote!,
    if (followUps != null) 'followUps': followUps!,
    if (components != null) 'components': components!,
    if (openUi != null) 'openUi': openUi!,
    if (written != null) 'written': written!,
    if (empty != null) 'empty': empty!,
    if (parts != null) 'parts': [for (final e in parts!) e.toJson()],
  };
}

final class AskMoment {
  const AskMoment({
    required this.chapter,
    required this.label,
    required this.quote,
    required this.href,
    required this.start,
    required this.end,
  });

  factory AskMoment.fromJson(Json json) => AskMoment(
    chapter: switch (json['chapter']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('chapter'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
  );

  final int chapter;
  final String label;
  final String quote;
  final String href;
  final int start;
  final int end;

  Json toJson() => {
    'chapter': chapter,
    'label': label,
    'quote': quote,
    'href': href,
    'start': start,
    'end': end,
  };
}

final class AskNote {
  const AskNote({this.chapter, required this.body, required this.quote});

  factory AskNote.fromJson(Json json) => AskNote(
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
  );

  final int? chapter;
  final String body;
  final String quote;

  Json toJson() => {
    if (chapter != null) 'chapter': chapter!,
    'body': body,
    'quote': quote,
  };
}

final class AskPartBarsItem {
  const AskPartBarsItem({required this.label, required this.value});

  factory AskPartBarsItem.fromJson(Json json) => AskPartBarsItem(
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    value: switch (json['value']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('value'),
    },
  );

  final String label;
  final int value;

  Json toJson() => {'label': label, 'value': value};
}

final class AskPartQuizItem {
  const AskPartQuizItem({
    required this.question,
    required this.choices,
    required this.answer,
    required this.explain,
  });

  factory AskPartQuizItem.fromJson(Json json) => AskPartQuizItem(
    question: switch (json['question']) {
      final v? => v as String,
      _ => throw const FormatException('question'),
    },
    choices: switch (json['choices']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('choices'),
    },
    answer: switch (json['answer']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('answer'),
    },
    explain: switch (json['explain']) {
      final v? => v as String,
      _ => throw const FormatException('explain'),
    },
  );

  final String question;
  final List<String> choices;
  final int answer;
  final String explain;

  Json toJson() => {
    'question': question,
    'choices': choices,
    'answer': answer,
    'explain': explain,
  };
}

final class AskPart {
  const AskPart({
    required this.id,
    required this.kind,
    required this.title,
    this.caption,
    this.columns,
    this.rows,
    this.tabs,
    this.bars,
    this.notes,
    this.quiz,
  });

  factory AskPart.fromJson(Json json) => AskPart(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    caption: switch (json['caption']) {
      null => null,
      final v => v as String,
    },
    columns: switch (json['columns']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    rows: switch (json['rows']) {
      null => null,
      final v => [
        for (final e in v as List) [for (final e in e as List) e as String],
      ],
    },
    tabs: switch (json['tabs']) {
      null => null,
      final v => [for (final e in v as List) AskTab.fromJson(e as Json)],
    },
    bars: switch (json['bars']) {
      null => null,
      final v => [
        for (final e in v as List) AskPartBarsItem.fromJson(e as Json),
      ],
    },
    notes: switch (json['notes']) {
      null => null,
      final v => [for (final e in v as List) AskNote.fromJson(e as Json)],
    },
    quiz: switch (json['quiz']) {
      null => null,
      final v => [
        for (final e in v as List) AskPartQuizItem.fromJson(e as Json),
      ],
    },
  );

  final String id;
  final String kind;
  final String title;
  final String? caption;
  final List<String>? columns;
  final List<List<String>>? rows;
  final List<AskTab>? tabs;
  final List<AskPartBarsItem>? bars;
  final List<AskNote>? notes;
  final List<AskPartQuizItem>? quiz;

  Json toJson() => {
    'id': id,
    'kind': kind,
    'title': title,
    if (caption != null) 'caption': caption!,
    if (columns != null) 'columns': columns!,
    if (rows != null) 'rows': rows!,
    if (tabs != null) 'tabs': [for (final e in tabs!) e.toJson()],
    if (bars != null) 'bars': [for (final e in bars!) e.toJson()],
    if (notes != null) 'notes': [for (final e in notes!) e.toJson()],
    if (quiz != null) 'quiz': [for (final e in quiz!) e.toJson()],
  };
}

final class AskRequest {
  const AskRequest({
    this.choice,
    this.operationId,
    required this.question,
    this.noteId,
    this.previous,
    this.model,
  });

  factory AskRequest.fromJson(Json json) => AskRequest(
    choice: switch (json['choice']) {
      null => null,
      final v => v as String,
    },
    operationId: switch (json['operationId']) {
      null => null,
      final v => v as String,
    },
    question: switch (json['question']) {
      final v? => v as String,
      _ => throw const FormatException('question'),
    },
    noteId: switch (json['noteId']) {
      null => null,
      final v => v as String,
    },
    previous: switch (json['previous']) {
      null => null,
      final v => v as String,
    },
    model: switch (json['model']) {
      null => null,
      final v => v as String,
    },
  );

  final String? choice;
  final String? operationId;
  final String question;
  final String? noteId;
  final String? previous;
  final String? model;

  Json toJson() => {
    if (choice != null) 'choice': choice!,
    if (operationId != null) 'operationId': operationId!,
    'question': question,
    if (noteId != null) 'noteId': noteId!,
    if (previous != null) 'previous': previous!,
    if (model != null) 'model': model!,
  };
}

final class AskTabEntriesItem {
  const AskTabEntriesItem({
    required this.term,
    required this.detail,
    this.chapter,
  });

  factory AskTabEntriesItem.fromJson(Json json) => AskTabEntriesItem(
    term: switch (json['term']) {
      final v? => v as String,
      _ => throw const FormatException('term'),
    },
    detail: switch (json['detail']) {
      final v? => v as String,
      _ => throw const FormatException('detail'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String term;
  final String detail;
  final int? chapter;

  Json toJson() => {
    'term': term,
    'detail': detail,
    if (chapter != null) 'chapter': chapter!,
  };
}

final class AskTab {
  const AskTab({required this.name_, required this.entries});

  factory AskTab.fromJson(Json json) => AskTab(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    entries: switch (json['entries']) {
      final v? => [
        for (final e in v as List) AskTabEntriesItem.fromJson(e as Json),
      ],
      _ => throw const FormatException('entries'),
    },
  );

  final String name_;
  final List<AskTabEntriesItem> entries;

  Json toJson() => {
    'name': name_,
    'entries': [for (final e in entries) e.toJson()],
  };
}

final class AssistantActionReceipt {
  const AssistantActionReceipt({
    required this.action,
    this.appliedWpm,
    this.chosenSeriesId,
    this.chosenEditionId,
    this.chosenHref,
    this.presentationRevision,
    this.cancelled,
  });

  factory AssistantActionReceipt.fromJson(Json json) => AssistantActionReceipt(
    action: switch (json['action']) {
      final v? => v as String,
      _ => throw const FormatException('action'),
    },
    appliedWpm: switch (json['appliedWpm']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chosenSeriesId: switch (json['chosenSeriesId']) {
      null => null,
      final v => v as String,
    },
    chosenEditionId: switch (json['chosenEditionId']) {
      null => null,
      final v => v as String,
    },
    chosenHref: switch (json['chosenHref']) {
      null => null,
      final v => v as String,
    },
    presentationRevision: switch (json['presentationRevision']) {
      null => null,
      final v => (v as num).toInt(),
    },
    cancelled: switch (json['cancelled']) {
      null => null,
      final v => v as bool,
    },
  );

  final String action;
  final int? appliedWpm;
  final String? chosenSeriesId;
  final String? chosenEditionId;
  final String? chosenHref;
  final int? presentationRevision;
  final bool? cancelled;

  Json toJson() => {
    'action': action,
    if (appliedWpm != null) 'appliedWpm': appliedWpm!,
    if (chosenSeriesId != null) 'chosenSeriesId': chosenSeriesId!,
    if (chosenEditionId != null) 'chosenEditionId': chosenEditionId!,
    if (chosenHref != null) 'chosenHref': chosenHref!,
    if (presentationRevision != null)
      'presentationRevision': presentationRevision!,
    if (cancelled != null) 'cancelled': cancelled!,
  };
}

final class AssistantCandidateOption {
  const AssistantCandidateOption({
    required this.optionId,
    required this.ordinal,
    required this.label,
    this.seriesId,
    this.editionId,
    this.href,
    this.requestedWpm,
  });

  factory AssistantCandidateOption.fromJson(Json json) =>
      AssistantCandidateOption(
        optionId: switch (json['optionId']) {
          final v? => v as String,
          _ => throw const FormatException('optionId'),
        },
        ordinal: switch (json['ordinal']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('ordinal'),
        },
        label: switch (json['label']) {
          final v? => v as String,
          _ => throw const FormatException('label'),
        },
        seriesId: switch (json['seriesId']) {
          null => null,
          final v => v as String,
        },
        editionId: switch (json['editionId']) {
          null => null,
          final v => v as String,
        },
        href: switch (json['href']) {
          null => null,
          final v => v as String,
        },
        requestedWpm: switch (json['requestedWpm']) {
          null => null,
          final v => (v as num).toInt(),
        },
      );

  final String optionId;
  final int ordinal;
  final String label;
  final String? seriesId;
  final String? editionId;
  final String? href;
  final int? requestedWpm;

  Json toJson() => {
    'optionId': optionId,
    'ordinal': ordinal,
    'label': label,
    if (seriesId != null) 'seriesId': seriesId!,
    if (editionId != null) 'editionId': editionId!,
    if (href != null) 'href': href!,
    if (requestedWpm != null) 'requestedWpm': requestedWpm!,
  };
}

final class AssistantCitation {
  const AssistantCitation({
    required this.editionId,
    required this.href,
    required this.start,
    required this.end,
    required this.quote,
  });

  factory AssistantCitation.fromJson(Json json) => AssistantCitation(
    editionId: switch (json['editionId']) {
      final v? => v as String,
      _ => throw const FormatException('editionId'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
  );

  final String editionId;
  final String href;
  final int start;
  final int end;
  final String quote;

  Json toJson() => {
    'editionId': editionId,
    'href': href,
    'start': start,
    'end': end,
    'quote': quote,
  };
}

final class AssistantTurnRequest {
  const AssistantTurnRequest({
    required this.query,
    this.editionId,
    this.href,
    this.offset,
    this.screenRevision,
    this.targetDisplayId,
    this.pendingTurnId,
    this.temporaryChapterHref,
    this.assistantName,
    this.operationId,
    this.availableCandidates,
  });

  factory AssistantTurnRequest.fromJson(Json json) => AssistantTurnRequest(
    query: switch (json['query']) {
      final v? => v as String,
      _ => throw const FormatException('query'),
    },
    editionId: switch (json['editionId']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    offset: switch (json['offset']) {
      null => null,
      final v => (v as num).toInt(),
    },
    screenRevision: switch (json['screenRevision']) {
      null => null,
      final v => (v as num).toInt(),
    },
    targetDisplayId: switch (json['targetDisplayId']) {
      null => null,
      final v => v as String,
    },
    pendingTurnId: switch (json['pendingTurnId']) {
      null => null,
      final v => v as String,
    },
    temporaryChapterHref: switch (json['temporaryChapterHref']) {
      null => null,
      final v => v as String,
    },
    assistantName: switch (json['assistantName']) {
      null => null,
      final v => v as String,
    },
    operationId: switch (json['operationId']) {
      null => null,
      final v => v as String,
    },
    availableCandidates: switch (json['availableCandidates']) {
      null => null,
      final v => [
        for (final e in v as List) AssistantCandidateOption.fromJson(e as Json),
      ],
    },
  );

  final String query;
  final String? editionId;
  final String? href;
  final int? offset;
  final int? screenRevision;
  final String? targetDisplayId;
  final String? pendingTurnId;
  final String? temporaryChapterHref;
  final String? assistantName;
  final String? operationId;
  final List<AssistantCandidateOption>? availableCandidates;

  Json toJson() => {
    'query': query,
    if (editionId != null) 'editionId': editionId!,
    if (href != null) 'href': href!,
    if (offset != null) 'offset': offset!,
    if (screenRevision != null) 'screenRevision': screenRevision!,
    if (targetDisplayId != null) 'targetDisplayId': targetDisplayId!,
    if (pendingTurnId != null) 'pendingTurnId': pendingTurnId!,
    if (temporaryChapterHref != null)
      'temporaryChapterHref': temporaryChapterHref!,
    if (assistantName != null) 'assistantName': assistantName!,
    if (operationId != null) 'operationId': operationId!,
    if (availableCandidates != null)
      'availableCandidates': [for (final e in availableCandidates!) e.toJson()],
  };
}

final class AssistantTurnResponse {
  const AssistantTurnResponse({
    required this.turnId,
    required this.assistantName,
    required this.intent,
    required this.reply,
    this.citations,
    this.receipt,
    this.pendingOptions,
    this.pendingExpiresAt,
    this.usedTemporaryChapter,
  });

  factory AssistantTurnResponse.fromJson(Json json) => AssistantTurnResponse(
    turnId: switch (json['turnId']) {
      final v? => v as String,
      _ => throw const FormatException('turnId'),
    },
    assistantName: switch (json['assistantName']) {
      final v? => v as String,
      _ => throw const FormatException('assistantName'),
    },
    intent: switch (json['intent']) {
      final v? => v as String,
      _ => throw const FormatException('intent'),
    },
    reply: switch (json['reply']) {
      final v? => v as String,
      _ => throw const FormatException('reply'),
    },
    citations: switch (json['citations']) {
      null => null,
      final v => [
        for (final e in v as List) AssistantCitation.fromJson(e as Json),
      ],
    },
    receipt: switch (json['receipt']) {
      null => null,
      final v => AssistantActionReceipt.fromJson(v as Json),
    },
    pendingOptions: switch (json['pendingOptions']) {
      null => null,
      final v => [
        for (final e in v as List) AssistantCandidateOption.fromJson(e as Json),
      ],
    },
    pendingExpiresAt: switch (json['pendingExpiresAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    usedTemporaryChapter: switch (json['usedTemporaryChapter']) {
      null => null,
      final v => v as String,
    },
  );

  final String turnId;
  final String assistantName;
  final String intent;
  final String reply;
  final List<AssistantCitation>? citations;
  final AssistantActionReceipt? receipt;
  final List<AssistantCandidateOption>? pendingOptions;
  final int? pendingExpiresAt;
  final String? usedTemporaryChapter;

  Json toJson() => {
    'turnId': turnId,
    'assistantName': assistantName,
    'intent': intent,
    'reply': reply,
    if (citations != null)
      'citations': [for (final e in citations!) e.toJson()],
    if (receipt != null) 'receipt': receipt!.toJson(),
    if (pendingOptions != null)
      'pendingOptions': [for (final e in pendingOptions!) e.toJson()],
    if (pendingExpiresAt != null) 'pendingExpiresAt': pendingExpiresAt!,
    if (usedTemporaryChapter != null)
      'usedTemporaryChapter': usedTemporaryChapter!,
  };
}

final class Audiobook {
  const Audiobook({
    required this.id,
    required this.library,
    required this.title,
    required this.authors,
    this.series,
    this.narrator,
    required this.state,
    this.lengthMs,
    required this.cover,
    required this.addedAt,
    this.place,
  });

  factory Audiobook.fromJson(Json json) => Audiobook(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    library: switch (json['library']) {
      final v? => v as String,
      _ => throw const FormatException('library'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    authors: switch (json['authors']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('authors'),
    },
    series: switch (json['series']) {
      null => null,
      final v => v as String,
    },
    narrator: switch (json['narrator']) {
      null => null,
      final v => v as String,
    },
    state: switch (json['state']) {
      final v? => AudiobookState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    lengthMs: switch (json['lengthMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    cover: switch (json['cover']) {
      final v? => v as bool,
      _ => throw const FormatException('cover'),
    },
    addedAt: switch (json['addedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('addedAt'),
    },
    place: switch (json['place']) {
      null => null,
      final v => AudiobookPlace.fromJson(v as Json),
    },
  );

  final String id;
  final String library;
  final String title;
  final List<String> authors;
  final String? series;
  final String? narrator;
  final AudiobookState state;
  final int? lengthMs;
  final bool cover;
  final int addedAt;
  final AudiobookPlace? place;

  Json toJson() => {
    'id': id,
    'library': library,
    'title': title,
    'authors': authors,
    if (series != null) 'series': series!,
    if (narrator != null) 'narrator': narrator!,
    'state': state.toJson(),
    if (lengthMs != null) 'lengthMs': lengthMs!,
    'cover': cover,
    'addedAt': addedAt,
    if (place != null) 'place': place!.toJson(),
  };
}

final class AudiobookChapter {
  const AudiobookChapter({
    this.title,
    required this.part,
    required this.startMs,
    this.endMs,
  });

  factory AudiobookChapter.fromJson(Json json) => AudiobookChapter(
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    part: switch (json['part']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('part'),
    },
    startMs: switch (json['startMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('startMs'),
    },
    endMs: switch (json['endMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String? title;
  final int part;
  final int startMs;
  final int? endMs;

  Json toJson() => {
    if (title != null) 'title': title!,
    'part': part,
    'startMs': startMs,
    if (endMs != null) 'endMs': endMs!,
  };
}

final class AudiobookDetails {
  const AudiobookDetails({
    required this.audiobook,
    this.about,
    this.language,
    this.year,
    required this.leftOut,
    required this.version,
    required this.parts,
    required this.chapters,
  });

  factory AudiobookDetails.fromJson(Json json) => AudiobookDetails(
    audiobook: switch (json['audiobook']) {
      final v? => Audiobook.fromJson(v as Json),
      _ => throw const FormatException('audiobook'),
    },
    about: switch (json['about']) {
      null => null,
      final v => v as String,
    },
    language: switch (json['language']) {
      null => null,
      final v => v as String,
    },
    year: switch (json['year']) {
      null => null,
      final v => (v as num).toInt(),
    },
    leftOut: switch (json['leftOut']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('leftOut'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    parts: switch (json['parts']) {
      final v? => [
        for (final e in v as List) AudiobookPart.fromJson(e as Json),
      ],
      _ => throw const FormatException('parts'),
    },
    chapters: switch (json['chapters']) {
      final v? => [
        for (final e in v as List) AudiobookChapter.fromJson(e as Json),
      ],
      _ => throw const FormatException('chapters'),
    },
  );

  final Audiobook audiobook;
  final String? about;
  final String? language;
  final int? year;
  final int leftOut;
  final String version;
  final List<AudiobookPart> parts;
  final List<AudiobookChapter> chapters;

  Json toJson() => {
    'audiobook': audiobook.toJson(),
    if (about != null) 'about': about!,
    if (language != null) 'language': language!,
    if (year != null) 'year': year!,
    'leftOut': leftOut,
    'version': version,
    'parts': [for (final e in parts) e.toJson()],
    'chapters': [for (final e in chapters) e.toJson()],
  };
}

final class AudiobookList {
  const AudiobookList({required this.audiobooks, required this.total});

  factory AudiobookList.fromJson(Json json) => AudiobookList(
    audiobooks: switch (json['audiobooks']) {
      final v? => [for (final e in v as List) Audiobook.fromJson(e as Json)],
      _ => throw const FormatException('audiobooks'),
    },
    total: switch (json['total']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('total'),
    },
  );

  final List<Audiobook> audiobooks;
  final int total;

  Json toJson() => {
    'audiobooks': [for (final e in audiobooks) e.toJson()],
    'total': total,
  };
}

final class AudiobookPart {
  const AudiobookPart({
    required this.mediaType,
    required this.bytes,
    this.lengthMs,
  });

  factory AudiobookPart.fromJson(Json json) => AudiobookPart(
    mediaType: switch (json['mediaType']) {
      final v? => v as String,
      _ => throw const FormatException('mediaType'),
    },
    bytes: switch (json['bytes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('bytes'),
    },
    lengthMs: switch (json['lengthMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String mediaType;
  final int bytes;
  final int? lengthMs;

  Json toJson() => {
    'mediaType': mediaType,
    'bytes': bytes,
    if (lengthMs != null) 'lengthMs': lengthMs!,
  };
}

final class AudiobookPlace {
  const AudiobookPlace({
    required this.part,
    required this.atMs,
    this.heardMs,
    required this.revision,
    required this.savedAt,
    this.savedBy,
  });

  factory AudiobookPlace.fromJson(Json json) => AudiobookPlace(
    part: switch (json['part']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('part'),
    },
    atMs: switch (json['atMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('atMs'),
    },
    heardMs: switch (json['heardMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    savedAt: switch (json['savedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('savedAt'),
    },
    savedBy: switch (json['savedBy']) {
      null => null,
      final v => v as String,
    },
  );

  final int part;
  final int atMs;
  final int? heardMs;
  final int revision;
  final int savedAt;
  final String? savedBy;

  Json toJson() => {
    'part': part,
    'atMs': atMs,
    if (heardMs != null) 'heardMs': heardMs!,
    'revision': revision,
    'savedAt': savedAt,
    if (savedBy != null) 'savedBy': savedBy!,
  };
}

final class AudiobookPlaceSave {
  const AudiobookPlaceSave({
    required this.version,
    required this.part,
    required this.atMs,
    this.device,
  });

  factory AudiobookPlaceSave.fromJson(Json json) => AudiobookPlaceSave(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    part: switch (json['part']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('part'),
    },
    atMs: switch (json['atMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('atMs'),
    },
    device: switch (json['device']) {
      null => null,
      final v => v as String,
    },
  );

  final String version;
  final int part;
  final int atMs;
  final String? device;

  Json toJson() => {
    'version': version,
    'part': part,
    'atMs': atMs,
    if (device != null) 'device': device!,
  };
}

enum AudiobookState {
  ready('ready'),
  protected('protected'),
  unreadable('unreadable');

  const AudiobookState(this.wire);
  final String wire;

  static AudiobookState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AudiobookState: $value'),
  );

  String toJson() => wire;
}

final class Author {
  const Author({
    required this.id,
    required this.name_,
    this.books,
    this.series,
    this.cover,
    this.read,
    this.status,
    this.letter,
    this.sortName,
    this.covers,
    this.portrait,
  });

  factory Author.fromJson(Json json) => Author(
    id: switch (json['id']) {
      final v? => ProviderId.fromJson(v),
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    books: switch (json['books']) {
      null => null,
      final v => (v as num).toInt(),
    },
    series: switch (json['series']) {
      null => null,
      final v => (v as num).toInt(),
    },
    cover: switch (json['cover']) {
      null => null,
      final v => v as String,
    },
    read: switch (json['read']) {
      null => null,
      final v => (v as num).toInt(),
    },
    status: switch (json['status']) {
      null => null,
      final v => v as String,
    },
    letter: switch (json['letter']) {
      null => null,
      final v => v as String,
    },
    sortName: switch (json['sortName']) {
      null => null,
      final v => v as String,
    },
    covers: switch (json['covers']) {
      null => null,
      final v => [for (final e in v as List) CoverBook.fromJson(e as Json)],
    },
    portrait: switch (json['portrait']) {
      null => null,
      final v => v as String,
    },
  );

  final ProviderId id;
  final String name_;
  final int? books;
  final int? series;
  final String? cover;
  final int? read;
  final String? status;
  final String? letter;
  final String? sortName;
  final List<CoverBook>? covers;
  final String? portrait;

  Json toJson() => {
    'id': id.toJson(),
    'name': name_,
    if (books != null) 'books': books!,
    if (series != null) 'series': series!,
    if (cover != null) 'cover': cover!,
    if (read != null) 'read': read!,
    if (status != null) 'status': status!,
    if (letter != null) 'letter': letter!,
    if (sortName != null) 'sortName': sortName!,
    if (covers != null) 'covers': [for (final e in covers!) e.toJson()],
    if (portrait != null) 'portrait': portrait!,
  };
}

final class AuthorBiography {
  const AuthorBiography({
    required this.text,
    this.language,
    required this.source,
  });

  factory AuthorBiography.fromJson(Json json) => AuthorBiography(
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    language: switch (json['language']) {
      null => null,
      final v => v as String,
    },
    source: switch (json['source']) {
      final v? => AuthorSource.fromJson(v as Json),
      _ => throw const FormatException('source'),
    },
  );

  final String text;
  final String? language;
  final AuthorSource source;

  Json toJson() => {
    'text': text,
    if (language != null) 'language': language!,
    'source': source.toJson(),
  };
}

final class AuthorBiographyText {
  const AuthorBiographyText({required this.text, this.language});

  factory AuthorBiographyText.fromJson(Json json) => AuthorBiographyText(
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    language: switch (json['language']) {
      null => null,
      final v => v as String,
    },
  );

  final String text;
  final String? language;

  Json toJson() => {'text': text, if (language != null) 'language': language!};
}

enum AuthorChoicesBiography {
  found('found'),
  own('own'),
  nothing('nothing');

  const AuthorChoicesBiography(this.wire);
  final String wire;

  static AuthorChoicesBiography fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown AuthorChoicesBiography: $value'),
  );

  String toJson() => wire;
}

enum AuthorChoicesPortrait {
  found('found'),
  own('own'),
  nothing('nothing');

  const AuthorChoicesPortrait(this.wire);
  final String wire;

  static AuthorChoicesPortrait fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown AuthorChoicesPortrait: $value'),
  );

  String toJson() => wire;
}

final class AuthorChoices {
  const AuthorChoices({required this.biography, required this.portrait});

  factory AuthorChoices.fromJson(Json json) => AuthorChoices(
    biography: switch (json['biography']) {
      final v? => AuthorChoicesBiography.fromJson(v),
      _ => throw const FormatException('biography'),
    },
    portrait: switch (json['portrait']) {
      final v? => AuthorChoicesPortrait.fromJson(v),
      _ => throw const FormatException('portrait'),
    },
  );

  final AuthorChoicesBiography biography;
  final AuthorChoicesPortrait portrait;

  Json toJson() => {
    'biography': biography.toJson(),
    'portrait': portrait.toJson(),
  };
}

final class AuthorDetail {
  const AuthorDetail({
    required this.id,
    required this.name_,
    required this.books,
    this.read,
    this.reading,
    this.series,
    this.sortName,
    this.biography,
    this.portrait,
    this.years,
    this.facts,
  });

  factory AuthorDetail.fromJson(Json json) => AuthorDetail(
    id: switch (json['id']) {
      final v? => ProviderId.fromJson(v),
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    books: switch (json['books']) {
      final v? => [for (final e in v as List) ShelfBook.fromJson(e as Json)],
      _ => throw const FormatException('books'),
    },
    read: switch (json['read']) {
      null => null,
      final v => (v as num).toInt(),
    },
    reading: switch (json['reading']) {
      null => null,
      final v => (v as num).toInt(),
    },
    series: switch (json['series']) {
      null => null,
      final v => (v as num).toInt(),
    },
    sortName: switch (json['sortName']) {
      null => null,
      final v => v as String,
    },
    biography: switch (json['biography']) {
      null => null,
      final v => AuthorBiography.fromJson(v as Json),
    },
    portrait: switch (json['portrait']) {
      null => null,
      final v => AuthorPortrait.fromJson(v as Json),
    },
    years: switch (json['years']) {
      null => null,
      final v => AuthorYears.fromJson(v as Json),
    },
    facts: switch (json['facts']) {
      null => null,
      final v => [for (final e in v as List) AuthorFacts.fromJson(e as Json)],
    },
  );

  final ProviderId id;
  final String name_;
  final List<ShelfBook> books;
  final int? read;
  final int? reading;
  final int? series;
  final String? sortName;
  final AuthorBiography? biography;
  final AuthorPortrait? portrait;
  final AuthorYears? years;
  final List<AuthorFacts>? facts;

  Json toJson() => {
    'id': id.toJson(),
    'name': name_,
    'books': [for (final e in books) e.toJson()],
    if (read != null) 'read': read!,
    if (reading != null) 'reading': reading!,
    if (series != null) 'series': series!,
    if (sortName != null) 'sortName': sortName!,
    if (biography != null) 'biography': biography!.toJson(),
    if (portrait != null) 'portrait': portrait!.toJson(),
    if (years != null) 'years': years!.toJson(),
    if (facts != null) 'facts': [for (final e in facts!) e.toJson()],
  };
}

final class AuthorFact {
  const AuthorFact({required this.label, required this.values_});

  factory AuthorFact.fromJson(Json json) => AuthorFact(
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    values_: switch (json['values']) {
      final v? => [
        for (final e in v as List) AuthorFactValue.fromJson(e as Json),
      ],
      _ => throw const FormatException('values'),
    },
  );

  final String label;
  final List<AuthorFactValue> values_;

  Json toJson() => {
    'label': label,
    'values': [for (final e in values_) e.toJson()],
  };
}

enum AuthorFactValueKind {
  text('text'),
  number('number'),
  date('date'),
  link('link');

  const AuthorFactValueKind(this.wire);
  final String wire;

  static AuthorFactValueKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AuthorFactValueKind: $value'),
  );

  String toJson() => wire;
}

final class AuthorFactValue {
  const AuthorFactValue({required this.kind, required this.text});

  factory AuthorFactValue.fromJson(Json json) => AuthorFactValue(
    kind: switch (json['kind']) {
      final v? => AuthorFactValueKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
  );

  final AuthorFactValueKind kind;
  final String text;

  Json toJson() => {'kind': kind.toJson(), 'text': text};
}

final class AuthorFacts {
  const AuthorFacts({required this.source, required this.facts});

  factory AuthorFacts.fromJson(Json json) => AuthorFacts(
    source: switch (json['source']) {
      final v? => AuthorSource.fromJson(v as Json),
      _ => throw const FormatException('source'),
    },
    facts: switch (json['facts']) {
      final v? => [for (final e in v as List) AuthorFact.fromJson(e as Json)],
      _ => throw const FormatException('facts'),
    },
  );

  final AuthorSource source;
  final List<AuthorFact> facts;

  Json toJson() => {
    'source': source.toJson(),
    'facts': [for (final e in facts) e.toJson()],
  };
}

final class AuthorFound {
  const AuthorFound({this.biography, this.portrait});

  factory AuthorFound.fromJson(Json json) => AuthorFound(
    biography: switch (json['biography']) {
      null => null,
      final v => AuthorSource.fromJson(v as Json),
    },
    portrait: switch (json['portrait']) {
      null => null,
      final v => AuthorSource.fromJson(v as Json),
    },
  );

  final AuthorSource? biography;
  final AuthorSource? portrait;

  Json toJson() => {
    if (biography != null) 'biography': biography!.toJson(),
    if (portrait != null) 'portrait': portrait!.toJson(),
  };
}

final class AuthorPortrait {
  const AuthorPortrait({
    required this.version,
    required this.width,
    required this.height,
    required this.source,
  });

  factory AuthorPortrait.fromJson(Json json) => AuthorPortrait(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    width: switch (json['width']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('width'),
    },
    height: switch (json['height']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('height'),
    },
    source: switch (json['source']) {
      final v? => AuthorSource.fromJson(v as Json),
      _ => throw const FormatException('source'),
    },
  );

  final String version;
  final int width;
  final int height;
  final AuthorSource source;

  Json toJson() => {
    'version': version,
    'width': width,
    'height': height,
    'source': source.toJson(),
  };
}

enum AuthorSourceKind {
  library('library'),
  source('source'),
  admin('admin');

  const AuthorSourceKind(this.wire);
  final String wire;

  static AuthorSourceKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AuthorSourceKind: $value'),
  );

  String toJson() => wire;
}

final class AuthorSource {
  const AuthorSource({
    required this.kind,
    required this.name_,
    this.link,
    this.licence,
    this.licenceLink,
    this.creator,
  });

  factory AuthorSource.fromJson(Json json) => AuthorSource(
    kind: switch (json['kind']) {
      final v? => AuthorSourceKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    link: switch (json['link']) {
      null => null,
      final v => v as String,
    },
    licence: switch (json['licence']) {
      null => null,
      final v => v as String,
    },
    licenceLink: switch (json['licenceLink']) {
      null => null,
      final v => v as String,
    },
    creator: switch (json['creator']) {
      null => null,
      final v => v as String,
    },
  );

  final AuthorSourceKind kind;
  final String name_;
  final String? link;
  final String? licence;
  final String? licenceLink;
  final String? creator;

  Json toJson() => {
    'kind': kind.toJson(),
    'name': name_,
    if (link != null) 'link': link!,
    if (licence != null) 'licence': licence!,
    if (licenceLink != null) 'licenceLink': licenceLink!,
    if (creator != null) 'creator': creator!,
  };
}

final class AuthorYears {
  const AuthorYears({this.born, this.died, required this.source});

  factory AuthorYears.fromJson(Json json) => AuthorYears(
    born: switch (json['born']) {
      null => null,
      final v => (v as num).toInt(),
    },
    died: switch (json['died']) {
      null => null,
      final v => (v as num).toInt(),
    },
    source: switch (json['source']) {
      final v? => AuthorSource.fromJson(v as Json),
      _ => throw const FormatException('source'),
    },
  );

  final int? born;
  final int? died;
  final AuthorSource source;

  Json toJson() => {
    if (born != null) 'born': born!,
    if (died != null) 'died': died!,
    'source': source.toJson(),
  };
}

final class Authors {
  const Authors({required this.authors});

  factory Authors.fromJson(Json json) => Authors(
    authors: switch (json['authors']) {
      final v? => [for (final e in v as List) Author.fromJson(e as Json)],
      _ => throw const FormatException('authors'),
    },
  );

  final List<Author> authors;

  Json toJson() => {
    'authors': [for (final e in authors) e.toJson()],
  };
}

final class AutomaticUpdates {
  const AutomaticUpdates({required this.on});

  factory AutomaticUpdates.fromJson(Json json) => AutomaticUpdates(
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
  );

  final bool on;

  Json toJson() => {'on': on};
}

enum AutomationTarget {
  markdown('markdown'),
  webhook('webhook'),
  readwise('readwise'),
  hook('hook');

  const AutomationTarget(this.wire);
  final String wire;

  static AutomationTarget fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AutomationTarget: $value'),
  );

  String toJson() => wire;
}

enum AutomationEventsItem {
  bookFinished('book.finished'),
  chapterCompleted('chapter.completed'),
  highlightCreated('highlight.created'),
  noteCreated('note.created'),
  quizCompleted('quiz.completed'),
  bookAdded('book.added');

  const AutomationEventsItem(this.wire);
  final String wire;

  static AutomationEventsItem fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown AutomationEventsItem: $value'),
  );

  String toJson() => wire;
}

final class Automation {
  const Automation({
    required this.id,
    required this.target,
    required this.label,
    required this.events,
    required this.paused,
    required this.createdAt,
    this.url,
    this.folder,
    this.plugin,
    this.hook,
    this.last,
    this.waiting,
  });

  factory Automation.fromJson(Json json) => Automation(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    target: switch (json['target']) {
      final v? => AutomationTarget.fromJson(v),
      _ => throw const FormatException('target'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    events: switch (json['events']) {
      final v? => [for (final e in v as List) AutomationEventsItem.fromJson(e)],
      _ => throw const FormatException('events'),
    },
    paused: switch (json['paused']) {
      final v? => v as bool,
      _ => throw const FormatException('paused'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    url: switch (json['url']) {
      null => null,
      final v => v as String,
    },
    folder: switch (json['folder']) {
      null => null,
      final v => v as String,
    },
    plugin: switch (json['plugin']) {
      null => null,
      final v => v as String,
    },
    hook: switch (json['hook']) {
      null => null,
      final v => v as String,
    },
    last: switch (json['last']) {
      null => null,
      final v => AutomationResult.fromJson(v as Json),
    },
    waiting: switch (json['waiting']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String id;
  final AutomationTarget target;
  final String label;
  final List<AutomationEventsItem> events;
  final bool paused;
  final int createdAt;
  final String? url;
  final String? folder;
  final String? plugin;
  final String? hook;
  final AutomationResult? last;
  final int? waiting;

  Json toJson() => {
    'id': id,
    'target': target.toJson(),
    'label': label,
    'events': [for (final e in events) e.toJson()],
    'paused': paused,
    'createdAt': createdAt,
    if (url != null) 'url': url!,
    if (folder != null) 'folder': folder!,
    if (plugin != null) 'plugin': plugin!,
    if (hook != null) 'hook': hook!,
    if (last != null) 'last': last!.toJson(),
    if (waiting != null) 'waiting': waiting!,
  };
}

enum AutomationChangeEventsItem {
  bookFinished('book.finished'),
  chapterCompleted('chapter.completed'),
  highlightCreated('highlight.created'),
  noteCreated('note.created'),
  quizCompleted('quiz.completed'),
  bookAdded('book.added');

  const AutomationChangeEventsItem(this.wire);
  final String wire;

  static AutomationChangeEventsItem fromJson(Object? value) =>
      values.firstWhere(
        (v) => v.wire == value,
        orElse: () =>
            throw FormatException('Unknown AutomationChangeEventsItem: $value'),
      );

  String toJson() => wire;
}

final class AutomationChange {
  const AutomationChange({this.paused, this.label, this.events});

  factory AutomationChange.fromJson(Json json) => AutomationChange(
    paused: switch (json['paused']) {
      null => null,
      final v => v as bool,
    },
    label: switch (json['label']) {
      null => null,
      final v => v as String,
    },
    events: switch (json['events']) {
      null => null,
      final v => [
        for (final e in v as List) AutomationChangeEventsItem.fromJson(e),
      ],
    },
  );

  final bool? paused;
  final String? label;
  final List<AutomationChangeEventsItem>? events;

  Json toJson() => {
    if (paused != null) 'paused': paused!,
    if (label != null) 'label': label!,
    if (events != null) 'events': [for (final e in events!) e.toJson()],
  };
}

final class AutomationCreated {
  const AutomationCreated({required this.automation, this.secret});

  factory AutomationCreated.fromJson(Json json) => AutomationCreated(
    automation: switch (json['automation']) {
      final v? => Automation.fromJson(v as Json),
      _ => throw const FormatException('automation'),
    },
    secret: switch (json['secret']) {
      null => null,
      final v => v as String,
    },
  );

  final Automation automation;
  final String? secret;

  Json toJson() => {
    'automation': automation.toJson(),
    if (secret != null) 'secret': secret!,
  };
}

final class AutomationDeliveries {
  const AutomationDeliveries({required this.deliveries});

  factory AutomationDeliveries.fromJson(Json json) => AutomationDeliveries(
    deliveries: switch (json['deliveries']) {
      final v? => [
        for (final e in v as List) AutomationDelivery.fromJson(e as Json),
      ],
      _ => throw const FormatException('deliveries'),
    },
  );

  final List<AutomationDelivery> deliveries;

  Json toJson() => {
    'deliveries': [for (final e in deliveries) e.toJson()],
  };
}

enum AutomationDeliveryState {
  pending('pending'),
  delivered('delivered'),
  skipped('skipped'),
  failed('failed');

  const AutomationDeliveryState(this.wire);
  final String wire;

  static AutomationDeliveryState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown AutomationDeliveryState: $value'),
  );

  String toJson() => wire;
}

final class AutomationDelivery {
  const AutomationDelivery({
    required this.event,
    required this.kind,
    required this.bookId,
    required this.happenedAt,
    required this.state,
    required this.attempts,
    this.detail,
    this.finishedAt,
    this.nextAt,
  });

  factory AutomationDelivery.fromJson(Json json) => AutomationDelivery(
    event: switch (json['event']) {
      final v? => v as String,
      _ => throw const FormatException('event'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    bookId: switch (json['bookId']) {
      final v? => v as String,
      _ => throw const FormatException('bookId'),
    },
    happenedAt: switch (json['happenedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('happenedAt'),
    },
    state: switch (json['state']) {
      final v? => AutomationDeliveryState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    attempts: switch (json['attempts']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('attempts'),
    },
    detail: switch (json['detail']) {
      null => null,
      final v => v as String,
    },
    finishedAt: switch (json['finishedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    nextAt: switch (json['nextAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String event;
  final String kind;
  final String bookId;
  final int happenedAt;
  final AutomationDeliveryState state;
  final int attempts;
  final String? detail;
  final int? finishedAt;
  final int? nextAt;

  Json toJson() => {
    'event': event,
    'kind': kind,
    'bookId': bookId,
    'happenedAt': happenedAt,
    'state': state.toJson(),
    'attempts': attempts,
    if (detail != null) 'detail': detail!,
    if (finishedAt != null) 'finishedAt': finishedAt!,
    if (nextAt != null) 'nextAt': nextAt!,
  };
}

enum AutomationInputTarget {
  markdown('markdown'),
  webhook('webhook'),
  readwise('readwise'),
  hook('hook');

  const AutomationInputTarget(this.wire);
  final String wire;

  static AutomationInputTarget fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown AutomationInputTarget: $value'),
  );

  String toJson() => wire;
}

enum AutomationInputEventsItem {
  bookFinished('book.finished'),
  chapterCompleted('chapter.completed'),
  highlightCreated('highlight.created'),
  noteCreated('note.created'),
  quizCompleted('quiz.completed'),
  bookAdded('book.added');

  const AutomationInputEventsItem(this.wire);
  final String wire;

  static AutomationInputEventsItem fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown AutomationInputEventsItem: $value'),
  );

  String toJson() => wire;
}

final class AutomationInput {
  const AutomationInput({
    required this.target,
    required this.label,
    required this.events,
    this.url,
    this.folder,
    this.token,
    this.plugin,
    this.hook,
  });

  factory AutomationInput.fromJson(Json json) => AutomationInput(
    target: switch (json['target']) {
      final v? => AutomationInputTarget.fromJson(v),
      _ => throw const FormatException('target'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    events: switch (json['events']) {
      final v? => [
        for (final e in v as List) AutomationInputEventsItem.fromJson(e),
      ],
      _ => throw const FormatException('events'),
    },
    url: switch (json['url']) {
      null => null,
      final v => v as String,
    },
    folder: switch (json['folder']) {
      null => null,
      final v => v as String,
    },
    token: switch (json['token']) {
      null => null,
      final v => v as String,
    },
    plugin: switch (json['plugin']) {
      null => null,
      final v => v as String,
    },
    hook: switch (json['hook']) {
      null => null,
      final v => v as String,
    },
  );

  final AutomationInputTarget target;
  final String label;
  final List<AutomationInputEventsItem> events;
  final String? url;
  final String? folder;
  final String? token;
  final String? plugin;
  final String? hook;

  Json toJson() => {
    'target': target.toJson(),
    'label': label,
    'events': [for (final e in events) e.toJson()],
    if (url != null) 'url': url!,
    if (folder != null) 'folder': folder!,
    if (token != null) 'token': token!,
    if (plugin != null) 'plugin': plugin!,
    if (hook != null) 'hook': hook!,
  };
}

final class AutomationList {
  const AutomationList({required this.automations, required this.targets});

  factory AutomationList.fromJson(Json json) => AutomationList(
    automations: switch (json['automations']) {
      final v? => [for (final e in v as List) Automation.fromJson(e as Json)],
      _ => throw const FormatException('automations'),
    },
    targets: switch (json['targets']) {
      final v? => [
        for (final e in v as List) AutomationTarget.fromJson(e as Json),
      ],
      _ => throw const FormatException('targets'),
    },
  );

  final List<Automation> automations;
  final List<AutomationTarget> targets;

  Json toJson() => {
    'automations': [for (final e in automations) e.toJson()],
    'targets': [for (final e in targets) e.toJson()],
  };
}

enum AutomationResultState {
  delivered('delivered'),
  skipped('skipped'),
  retrying('retrying'),
  failed('failed');

  const AutomationResultState(this.wire);
  final String wire;

  static AutomationResultState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown AutomationResultState: $value'),
  );

  String toJson() => wire;
}

final class AutomationResult {
  const AutomationResult({required this.state, required this.at, this.detail});

  factory AutomationResult.fromJson(Json json) => AutomationResult(
    state: switch (json['state']) {
      final v? => AutomationResultState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    detail: switch (json['detail']) {
      null => null,
      final v => v as String,
    },
  );

  final AutomationResultState state;
  final int at;
  final String? detail;

  Json toJson() => {
    'state': state.toJson(),
    'at': at,
    if (detail != null) 'detail': detail!,
  };
}

enum AutomationTestResultState {
  delivered('delivered'),
  skipped('skipped'),
  retrying('retrying'),
  failed('failed');

  const AutomationTestResultState(this.wire);
  final String wire;

  static AutomationTestResultState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown AutomationTestResultState: $value'),
  );

  String toJson() => wire;
}

final class AutomationTestResult {
  const AutomationTestResult({required this.state, this.detail});

  factory AutomationTestResult.fromJson(Json json) => AutomationTestResult(
    state: switch (json['state']) {
      final v? => AutomationTestResultState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    detail: switch (json['detail']) {
      null => null,
      final v => v as String,
    },
  );

  final AutomationTestResultState state;
  final String? detail;

  Json toJson() => {
    'state': state.toJson(),
    if (detail != null) 'detail': detail!,
  };
}

final class BackupCopies {
  const BackupCopies({required this.copies});

  factory BackupCopies.fromJson(Json json) => BackupCopies(
    copies: switch (json['copies']) {
      final v? => [for (final e in v as List) BackupCopy.fromJson(e as Json)],
      _ => throw const FormatException('copies'),
    },
  );

  final List<BackupCopy> copies;

  Json toJson() => {
    'copies': [for (final e in copies) e.toJson()],
  };
}

final class BackupCopy {
  const BackupCopy({
    required this.copy,
    required this.number,
    required this.madeAt,
    required this.bytes,
    required this.books,
    required this.complete,
  });

  factory BackupCopy.fromJson(Json json) => BackupCopy(
    copy: switch (json['copy']) {
      final v? => v as String,
      _ => throw const FormatException('copy'),
    },
    number: switch (json['number']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('number'),
    },
    madeAt: switch (json['madeAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('madeAt'),
    },
    bytes: switch (json['bytes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('bytes'),
    },
    books: switch (json['books']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('books'),
    },
    complete: switch (json['complete']) {
      final v? => v as bool,
      _ => throw const FormatException('complete'),
    },
  );

  final String copy;
  final int number;
  final int madeAt;
  final int bytes;
  final int books;
  final bool complete;

  Json toJson() => {
    'copy': copy,
    'number': number,
    'madeAt': madeAt,
    'bytes': bytes,
    'books': books,
    'complete': complete,
  };
}

final class BackupCopyRestore {
  const BackupCopyRestore({
    this.storage,
    required this.recoveryKey,
    required this.copy,
  });

  factory BackupCopyRestore.fromJson(Json json) => BackupCopyRestore(
    storage: switch (json['storage']) {
      null => null,
      final v => BackupStorageChange.fromJson(v as Json),
    },
    recoveryKey: switch (json['recoveryKey']) {
      final v? => v as String,
      _ => throw const FormatException('recoveryKey'),
    },
    copy: switch (json['copy']) {
      final v? => v as String,
      _ => throw const FormatException('copy'),
    },
  );

  final BackupStorageChange? storage;
  final String recoveryKey;
  final String copy;

  Json toJson() => {
    if (storage != null) 'storage': storage!.toJson(),
    'recoveryKey': recoveryKey,
    'copy': copy,
  };
}

final class BackupCopySearch {
  const BackupCopySearch({this.storage, required this.recoveryKey});

  factory BackupCopySearch.fromJson(Json json) => BackupCopySearch(
    storage: switch (json['storage']) {
      null => null,
      final v => BackupStorageChange.fromJson(v as Json),
    },
    recoveryKey: switch (json['recoveryKey']) {
      final v? => v as String,
      _ => throw const FormatException('recoveryKey'),
    },
  );

  final BackupStorageChange? storage;
  final String recoveryKey;

  Json toJson() => {
    if (storage != null) 'storage': storage!.toJson(),
    'recoveryKey': recoveryKey,
  };
}

final class BackupEffects {
  const BackupEffects({required this.passwords, required this.passkeys});

  factory BackupEffects.fromJson(Json json) => BackupEffects(
    passwords: switch (json['passwords']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    passkeys: switch (json['passkeys']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final List<String>? passwords;
  final List<String>? passkeys;

  Json toJson() => {
    'passwords': passwords == null ? null : passwords!,
    'passkeys': passkeys == null ? null : passkeys!,
  };
}

final class BackupStorage {
  const BackupStorage({
    required this.address,
    required this.bucket,
    required this.region,
    required this.keyId,
    required this.on,
    required this.unconfirmed,
    this.last,
    this.sending,
    this.problem,
    this.goneAt,
  });

  factory BackupStorage.fromJson(Json json) => BackupStorage(
    address: switch (json['address']) {
      final v? => v as String,
      _ => throw const FormatException('address'),
    },
    bucket: switch (json['bucket']) {
      final v? => v as String,
      _ => throw const FormatException('bucket'),
    },
    region: switch (json['region']) {
      final v? => v as String,
      _ => throw const FormatException('region'),
    },
    keyId: switch (json['keyId']) {
      final v? => v as String,
      _ => throw const FormatException('keyId'),
    },
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
    unconfirmed: switch (json['unconfirmed']) {
      final v? => v as bool,
      _ => throw const FormatException('unconfirmed'),
    },
    last: switch (json['last']) {
      null => null,
      final v => SentCopy.fromJson(v as Json),
    },
    sending: switch (json['sending']) {
      null => null,
      final v => CopyProgress.fromJson(v as Json),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => CopyProblem.fromJson(v as Json),
    },
    goneAt: switch (json['goneAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String address;
  final String bucket;
  final String region;
  final String keyId;
  final bool on;
  final bool unconfirmed;
  final SentCopy? last;
  final CopyProgress? sending;
  final CopyProblem? problem;
  final int? goneAt;

  Json toJson() => {
    'address': address,
    'bucket': bucket,
    'region': region,
    'keyId': keyId,
    'on': on,
    'unconfirmed': unconfirmed,
    if (last != null) 'last': last!.toJson(),
    if (sending != null) 'sending': sending!.toJson(),
    if (problem != null) 'problem': problem!.toJson(),
    if (goneAt != null) 'goneAt': goneAt!,
  };
}

final class BackupStorageChange {
  const BackupStorageChange({
    required this.address,
    required this.bucket,
    this.region,
    required this.keyId,
    this.secret,
  });

  factory BackupStorageChange.fromJson(Json json) => BackupStorageChange(
    address: switch (json['address']) {
      final v? => v as String,
      _ => throw const FormatException('address'),
    },
    bucket: switch (json['bucket']) {
      final v? => v as String,
      _ => throw const FormatException('bucket'),
    },
    region: switch (json['region']) {
      null => null,
      final v => v as String,
    },
    keyId: switch (json['keyId']) {
      final v? => v as String,
      _ => throw const FormatException('keyId'),
    },
    secret: switch (json['secret']) {
      null => null,
      final v => v as String,
    },
  );

  final String address;
  final String bucket;
  final String? region;
  final String keyId;
  final String? secret;

  Json toJson() => {
    'address': address,
    'bucket': bucket,
    if (region != null) 'region': region!,
    'keyId': keyId,
    if (secret != null) 'secret': secret!,
  };
}

final class BackupStorageSaved {
  const BackupStorageSaved({this.recoveryKey, required this.backups});

  factory BackupStorageSaved.fromJson(Json json) => BackupStorageSaved(
    recoveryKey: switch (json['recoveryKey']) {
      null => null,
      final v => v as String,
    },
    backups: switch (json['backups']) {
      final v? => ServerBackups.fromJson(v as Json),
      _ => throw const FormatException('backups'),
    },
  );

  final String? recoveryKey;
  final ServerBackups backups;

  Json toJson() => {
    if (recoveryKey != null) 'recoveryKey': recoveryKey!,
    'backups': backups.toJson(),
  };
}

final class BlockDescriptor {
  const BlockDescriptor({
    required this.id,
    required this.href,
    required this.spineIndex,
    required this.start,
    required this.end,
    required this.sha256,
  });

  factory BlockDescriptor.fromJson(Json json) => BlockDescriptor(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    spineIndex: switch (json['spineIndex']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('spineIndex'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    sha256: switch (json['sha256']) {
      final v? => v as String,
      _ => throw const FormatException('sha256'),
    },
  );

  final String id;
  final String href;
  final int spineIndex;
  final int start;
  final int end;
  final String sha256;

  Json toJson() => {
    'id': id,
    'href': href,
    'spineIndex': spineIndex,
    'start': start,
    'end': end,
    'sha256': sha256,
  };
}

final class BookAbout {
  const BookAbout({
    this.summary,
    this.genres,
    this.year,
    this.writers,
    this.language,
    this.isbn,
    this.pages,
    this.words,
  });

  factory BookAbout.fromJson(Json json) => BookAbout(
    summary: switch (json['summary']) {
      null => null,
      final v => v as String,
    },
    genres: switch (json['genres']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    year: switch (json['year']) {
      null => null,
      final v => (v as num).toInt(),
    },
    writers: switch (json['writers']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    language: switch (json['language']) {
      null => null,
      final v => v as String,
    },
    isbn: switch (json['isbn']) {
      null => null,
      final v => v as String,
    },
    pages: switch (json['pages']) {
      null => null,
      final v => (v as num).toInt(),
    },
    words: switch (json['words']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String? summary;
  final List<String>? genres;
  final int? year;
  final List<String>? writers;
  final String? language;
  final String? isbn;
  final int? pages;
  final int? words;

  Json toJson() => {
    if (summary != null) 'summary': summary!,
    if (genres != null) 'genres': genres!,
    if (year != null) 'year': year!,
    if (writers != null) 'writers': writers!,
    if (language != null) 'language': language!,
    if (isbn != null) 'isbn': isbn!,
    if (pages != null) 'pages': pages!,
    if (words != null) 'words': words!,
  };
}

final class BookAuthor {
  const BookAuthor({required this.id, required this.name_});

  factory BookAuthor.fromJson(Json json) => BookAuthor(
    id: switch (json['id']) {
      final v? => ProviderId.fromJson(v),
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
  );

  final ProviderId id;
  final String name_;

  Json toJson() => {'id': id.toJson(), 'name': name_};
}

final class BookCatchUp {
  const BookCatchUp({
    this.lastReadAt,
    required this.minutesRead,
    required this.again,
    this.place,
    required this.state,
    required this.plain,
    this.lastLinesTitle,
    this.told,
  });

  factory BookCatchUp.fromJson(Json json) => BookCatchUp(
    lastReadAt: switch (json['lastReadAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    minutesRead: switch (json['minutesRead']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('minutesRead'),
    },
    again: switch (json['again']) {
      final v? => v as bool,
      _ => throw const FormatException('again'),
    },
    place: switch (json['place']) {
      null => null,
      final v => CatchUpPlace.fromJson(v as Json),
    },
    state: switch (json['state']) {
      final v? => CatchUpState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    plain: switch (json['plain']) {
      final v? => CatchUpPlain.fromJson(v as Json),
      _ => throw const FormatException('plain'),
    },
    lastLinesTitle: switch (json['lastLinesTitle']) {
      null => null,
      final v => v as String,
    },
    told: switch (json['told']) {
      null => null,
      final v => CatchUpTold.fromJson(v as Json),
    },
  );

  final int? lastReadAt;
  final int minutesRead;
  final bool again;
  final CatchUpPlace? place;
  final CatchUpState state;
  final CatchUpPlain plain;
  final String? lastLinesTitle;
  final CatchUpTold? told;

  Json toJson() => {
    if (lastReadAt != null) 'lastReadAt': lastReadAt!,
    'minutesRead': minutesRead,
    'again': again,
    if (place != null) 'place': place!.toJson(),
    'state': state.toJson(),
    'plain': plain.toJson(),
    if (lastLinesTitle != null) 'lastLinesTitle': lastLinesTitle!,
    if (told != null) 'told': told!.toJson(),
  };
}

final class BookDetail {
  const BookDetail({
    required this.book,
    required this.canRead,
    required this.sections,
    this.contents,
    this.printedChapters,
    required this.enrichments,
    required this.notes,
    this.about,
    this.series,
    this.shared,
    this.ownCover,
  });

  factory BookDetail.fromJson(Json json) => BookDetail(
    book: switch (json['book']) {
      final v? => HomeBook.fromJson(v as Json),
      _ => throw const FormatException('book'),
    },
    canRead: switch (json['canRead']) {
      final v? => v as bool,
      _ => throw const FormatException('canRead'),
    },
    sections: switch (json['sections']) {
      final v? => [for (final e in v as List) SectionInfo.fromJson(e as Json)],
      _ => throw const FormatException('sections'),
    },
    contents: switch (json['contents']) {
      null => null,
      final v => [for (final e in v as List) ContentsEntry.fromJson(e as Json)],
    },
    printedChapters: switch (json['printedChapters']) {
      null => null,
      final v => [for (final e in v as List) PrintedStart.fromJson(e as Json)],
    },
    enrichments: switch (json['enrichments']) {
      final v? => [
        for (final e in v as List) BookEnrichment.fromJson(e as Json),
      ],
      _ => throw const FormatException('enrichments'),
    },
    notes: switch (json['notes']) {
      final v? => [for (final e in v as List) HomeNote.fromJson(e as Json)],
      _ => throw const FormatException('notes'),
    },
    about: switch (json['about']) {
      null => null,
      final v => BookAbout.fromJson(v as Json),
    },
    series: switch (json['series']) {
      null => null,
      final v => BookSeries.fromJson(v as Json),
    },
    shared: switch (json['shared']) {
      null => null,
      final v => v as bool,
    },
    ownCover: switch (json['ownCover']) {
      null => null,
      final v => BookOwnCover.fromJson(v as Json),
    },
  );

  final HomeBook book;
  final bool canRead;
  final List<SectionInfo> sections;
  final List<ContentsEntry>? contents;
  final List<PrintedStart>? printedChapters;
  final List<BookEnrichment> enrichments;
  final List<HomeNote> notes;
  final BookAbout? about;
  final BookSeries? series;
  final bool? shared;
  final BookOwnCover? ownCover;

  Json toJson() => {
    'book': book.toJson(),
    'canRead': canRead,
    'sections': [for (final e in sections) e.toJson()],
    if (contents != null) 'contents': [for (final e in contents!) e.toJson()],
    if (printedChapters != null)
      'printedChapters': [for (final e in printedChapters!) e.toJson()],
    'enrichments': [for (final e in enrichments) e.toJson()],
    'notes': [for (final e in notes) e.toJson()],
    if (about != null) 'about': about!.toJson(),
    if (series != null) 'series': series!.toJson(),
    if (shared != null) 'shared': shared!,
    if (ownCover != null) 'ownCover': ownCover!.toJson(),
  };
}

final class BookEnrichment {
  const BookEnrichment({
    required this.fieldKey,
    required this.title,
    required this.category,
    required this.valueText,
    required this.quote,
    required this.quoteHref,
  });

  factory BookEnrichment.fromJson(Json json) => BookEnrichment(
    fieldKey: switch (json['fieldKey']) {
      final v? => v as String,
      _ => throw const FormatException('fieldKey'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    category: switch (json['category']) {
      final v? => v as String,
      _ => throw const FormatException('category'),
    },
    valueText: switch (json['valueText']) {
      final v? => v as String,
      _ => throw const FormatException('valueText'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    quoteHref: switch (json['quoteHref']) {
      final v? => v as String,
      _ => throw const FormatException('quoteHref'),
    },
  );

  final String fieldKey;
  final String title;
  final String category;
  final String valueText;
  final String quote;
  final String quoteHref;

  Json toJson() => {
    'fieldKey': fieldKey,
    'title': title,
    'category': category,
    'valueText': valueText,
    'quote': quote,
    'quoteHref': quoteHref,
  };
}

final class BookFilm {
  const BookFilm({
    required this.work,
    required this.kind,
    required this.title,
    this.year,
    required this.relation,
    required this.trailer,
    required this.watchable,
    required this.pictures,
  });

  factory BookFilm.fromJson(Json json) => BookFilm(
    work: switch (json['work']) {
      final v? => v as String,
      _ => throw const FormatException('work'),
    },
    kind: switch (json['kind']) {
      final v? => ScreenKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    year: switch (json['year']) {
      null => null,
      final v => (v as num).toInt(),
    },
    relation: switch (json['relation']) {
      final v? => ScreenRelation.fromJson(v),
      _ => throw const FormatException('relation'),
    },
    trailer: switch (json['trailer']) {
      final v? => v as bool,
      _ => throw const FormatException('trailer'),
    },
    watchable: switch (json['watchable']) {
      final v? => v as bool,
      _ => throw const FormatException('watchable'),
    },
    pictures: switch (json['pictures']) {
      final v? => [for (final e in v as List) VideoPicture.fromJson(e as Json)],
      _ => throw const FormatException('pictures'),
    },
  );

  final String work;
  final ScreenKind kind;
  final String title;
  final int? year;
  final ScreenRelation relation;
  final bool trailer;
  final bool watchable;
  final List<VideoPicture> pictures;

  Json toJson() => {
    'work': work,
    'kind': kind.toJson(),
    'title': title,
    if (year != null) 'year': year!,
    'relation': relation.toJson(),
    'trailer': trailer,
    'watchable': watchable,
    'pictures': [for (final e in pictures) e.toJson()],
  };
}

final class BookFoundCover {
  const BookFoundCover({required this.kind, this.name_});

  factory BookFoundCover.fromJson(Json json) => BookFoundCover(
    kind: switch (json['kind']) {
      final v? => BookFoundCoverKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    name_: switch (json['name']) {
      null => null,
      final v => v as String,
    },
  );

  final BookFoundCoverKind kind;
  final String? name_;

  Json toJson() => {'kind': kind.toJson(), if (name_ != null) 'name': name_!};
}

enum BookFoundCoverKind {
  file('file'),
  library('library'),
  source('source'),
  none('none');

  const BookFoundCoverKind(this.wire);
  final String wire;

  static BookFoundCoverKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown BookFoundCoverKind: $value'),
  );

  String toJson() => wire;
}

final class BookHistory {
  const BookHistory({
    required this.bookId,
    required this.title,
    this.started,
    this.finishes,
    this.minutes,
    this.rating,
    this.lastRead,
    this.startedDay,
    this.finishDays,
  });

  factory BookHistory.fromJson(Json json) => BookHistory(
    bookId: switch (json['bookId']) {
      final v? => v as String,
      _ => throw const FormatException('bookId'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    started: switch (json['started']) {
      null => null,
      final v => (v as num).toInt(),
    },
    finishes: switch (json['finishes']) {
      null => null,
      final v => [for (final e in v as List) (e as num).toInt()],
    },
    minutes: switch (json['minutes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    rating: switch (json['rating']) {
      null => null,
      final v => v as String,
    },
    lastRead: switch (json['lastRead']) {
      null => null,
      final v => (v as num).toInt(),
    },
    startedDay: switch (json['startedDay']) {
      null => null,
      final v => (v as num).toInt(),
    },
    finishDays: switch (json['finishDays']) {
      null => null,
      final v => [for (final e in v as List) (e as num).toInt()],
    },
  );

  final String bookId;
  final String title;
  final int? started;
  final List<int>? finishes;
  final int? minutes;
  final String? rating;
  final int? lastRead;
  final int? startedDay;
  final List<int>? finishDays;

  Json toJson() => {
    'bookId': bookId,
    'title': title,
    if (started != null) 'started': started!,
    if (finishes != null) 'finishes': finishes!,
    if (minutes != null) 'minutes': minutes!,
    if (rating != null) 'rating': rating!,
    if (lastRead != null) 'lastRead': lastRead!,
    if (startedDay != null) 'startedDay': startedDay!,
    if (finishDays != null) 'finishDays': finishDays!,
  };
}

final class BookJournal {
  const BookJournal({
    required this.book,
    required this.title,
    required this.pages,
    required this.pageCount,
    required this.questions,
    required this.scraps,
    required this.scrapCount,
    this.next,
    this.canMakeOnePage,
  });

  factory BookJournal.fromJson(Json json) => BookJournal(
    book: switch (json['book']) {
      final v? => v as String,
      _ => throw const FormatException('book'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    pages: switch (json['pages']) {
      final v? => [for (final e in v as List) NotePageCard.fromJson(e as Json)],
      _ => throw const FormatException('pages'),
    },
    pageCount: switch (json['pageCount']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('pageCount'),
    },
    questions: switch (json['questions']) {
      final v? => [for (final e in v as List) NoteQuestion.fromJson(e as Json)],
      _ => throw const FormatException('questions'),
    },
    scraps: switch (json['scraps']) {
      final v? => [for (final e in v as List) NoteScrap.fromJson(e as Json)],
      _ => throw const FormatException('scraps'),
    },
    scrapCount: switch (json['scrapCount']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('scrapCount'),
    },
    next: switch (json['next']) {
      null => null,
      final v => v as String,
    },
    canMakeOnePage: switch (json['canMakeOnePage']) {
      null => null,
      final v => v as bool,
    },
  );

  final String book;
  final String title;
  final List<NotePageCard> pages;
  final int pageCount;
  final List<NoteQuestion> questions;
  final List<NoteScrap> scraps;
  final int scrapCount;
  final String? next;
  final bool? canMakeOnePage;

  Json toJson() => {
    'book': book,
    'title': title,
    'pages': [for (final e in pages) e.toJson()],
    'pageCount': pageCount,
    'questions': [for (final e in questions) e.toJson()],
    'scraps': [for (final e in scraps) e.toJson()],
    'scrapCount': scrapCount,
    if (next != null) 'next': next!,
    if (canMakeOnePage != null) 'canMakeOnePage': canMakeOnePage!,
  };
}

final class BookLoans {
  const BookLoans({
    required this.enabled,
    this.borrowed,
    this.lent,
    this.candidates,
  });

  factory BookLoans.fromJson(Json json) => BookLoans(
    enabled: switch (json['enabled']) {
      final v? => v as bool,
      _ => throw const FormatException('enabled'),
    },
    borrowed: switch (json['borrowed']) {
      null => null,
      final v => BorrowedLoan.fromJson(v as Json),
    },
    lent: switch (json['lent']) {
      null => null,
      final v => [for (final e in v as List) LentLoan.fromJson(e as Json)],
    },
    candidates: switch (json['candidates']) {
      null => null,
      final v => [for (final e in v as List) LoanCandidate.fromJson(e as Json)],
    },
  );

  final bool enabled;
  final BorrowedLoan? borrowed;
  final List<LentLoan>? lent;
  final List<LoanCandidate>? candidates;

  Json toJson() => {
    'enabled': enabled,
    if (borrowed != null) 'borrowed': borrowed!.toJson(),
    if (lent != null) 'lent': [for (final e in lent!) e.toJson()],
    if (candidates != null)
      'candidates': [for (final e in candidates!) e.toJson()],
  };
}

enum BookMarksRating {
  loved('loved'),
  liked('liked'),
  not('not');

  const BookMarksRating(this.wire);
  final String wire;

  static BookMarksRating fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown BookMarksRating: $value'),
  );

  String toJson() => wire;
}

final class BookMarks {
  const BookMarks({this.finished, this.hidden, this.next, this.rating});

  factory BookMarks.fromJson(Json json) => BookMarks(
    finished: switch (json['finished']) {
      null => null,
      final v => v as bool,
    },
    hidden: switch (json['hidden']) {
      null => null,
      final v => v as bool,
    },
    next: switch (json['next']) {
      null => null,
      final v => v as bool,
    },
    rating: switch (json['rating']) {
      null => null,
      final v => BookMarksRating.fromJson(v),
    },
  );

  final bool? finished;
  final bool? hidden;
  final bool? next;
  final BookMarksRating? rating;

  Json toJson() => {
    if (finished != null) 'finished': finished!,
    if (hidden != null) 'hidden': hidden!,
    if (next != null) 'next': next!,
    if (rating != null) 'rating': rating!.toJson(),
  };
}

final class BookMarksChange {
  const BookMarksChange({this.finished, this.hidden, this.next, this.rating});

  factory BookMarksChange.fromJson(Json json) => BookMarksChange(
    finished: switch (json['finished']) {
      null => null,
      final v => v as bool,
    },
    hidden: switch (json['hidden']) {
      null => null,
      final v => v as bool,
    },
    next: switch (json['next']) {
      null => null,
      final v => v as bool,
    },
    rating: switch (json['rating']) {
      null => null,
      final v => v as String,
    },
  );

  final bool? finished;
  final bool? hidden;
  final bool? next;
  final String? rating;

  Json toJson() => {
    if (finished != null) 'finished': finished!,
    if (hidden != null) 'hidden': hidden!,
    if (next != null) 'next': next!,
    if (rating != null) 'rating': rating!,
  };
}

final class BookMusic {
  const BookMusic({required this.on, this.book, required this.chapters});

  factory BookMusic.fromJson(Json json) => BookMusic(
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
    book: switch (json['book']) {
      null => null,
      final v => MusicChoice.fromJson(v as Json),
    },
    chapters: switch (json['chapters']) {
      final v? => [for (final e in v as List) ChapterMusic.fromJson(e as Json)],
      _ => throw const FormatException('chapters'),
    },
  );

  final bool on;
  final MusicChoice? book;
  final List<ChapterMusic> chapters;

  Json toJson() => {
    'on': on,
    if (book != null) 'book': book!.toJson(),
    'chapters': [for (final e in chapters) e.toJson()],
  };
}

final class BookMusicChange {
  const BookMusicChange({
    this.on,
    this.set,
    this.source,
    this.item,
    this.edition,
    this.chapters,
  });

  factory BookMusicChange.fromJson(Json json) => BookMusicChange(
    on: switch (json['on']) {
      null => null,
      final v => v as bool,
    },
    set: switch (json['set']) {
      null => null,
      final v => BookMusicSet.fromJson(v),
    },
    source: switch (json['source']) {
      null => null,
      final v => v as String,
    },
    item: switch (json['item']) {
      null => null,
      final v => v as String,
    },
    edition: switch (json['edition']) {
      null => null,
      final v => v as String,
    },
    chapters: switch (json['chapters']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final bool? on;
  final BookMusicSet? set;
  final String? source;
  final String? item;
  final String? edition;
  final List<String>? chapters;

  Json toJson() => {
    if (on != null) 'on': on!,
    if (set != null) 'set': set!.toJson(),
    if (source != null) 'source': source!,
    if (item != null) 'item': item!,
    if (edition != null) 'edition': edition!,
    if (chapters != null) 'chapters': chapters!,
  };
}

enum BookMusicSet {
  music('music'),
  none('none'),
  nothing('nothing');

  const BookMusicSet(this.wire);
  final String wire;

  static BookMusicSet fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown BookMusicSet: $value'),
  );

  String toJson() => wire;
}

final class BookOwnCover {
  const BookOwnCover({
    this.version,
    this.drawn,
    this.you,
    required this.editable,
    required this.found,
  });

  factory BookOwnCover.fromJson(Json json) => BookOwnCover(
    version: switch (json['version']) {
      null => null,
      final v => v as String,
    },
    drawn: switch (json['drawn']) {
      null => null,
      final v => v as bool,
    },
    you: switch (json['you']) {
      null => null,
      final v => v as bool,
    },
    editable: switch (json['editable']) {
      final v? => v as bool,
      _ => throw const FormatException('editable'),
    },
    found: switch (json['found']) {
      final v? => BookFoundCover.fromJson(v as Json),
      _ => throw const FormatException('found'),
    },
  );

  final String? version;
  final bool? drawn;
  final bool? you;
  final bool editable;
  final BookFoundCover found;

  Json toJson() => {
    if (version != null) 'version': version!,
    if (drawn != null) 'drawn': drawn!,
    if (you != null) 'you': you!,
    'editable': editable,
    'found': found.toJson(),
  };
}

final class BookPrivacy {
  const BookPrivacy({required this.revision, required this.private});

  factory BookPrivacy.fromJson(Json json) => BookPrivacy(
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    private: switch (json['private']) {
      final v? => v as bool,
      _ => throw const FormatException('private'),
    },
  );

  final int revision;
  final bool private;

  Json toJson() => {'revision': revision, 'private': private};
}

final class BookRecording {
  const BookRecording({
    required this.id,
    required this.alone,
    required this.playable,
    this.narrator,
    this.lengthMs,
    this.leftMs,
    this.percent,
    required this.latest,
  });

  factory BookRecording.fromJson(Json json) => BookRecording(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    alone: switch (json['alone']) {
      final v? => v as bool,
      _ => throw const FormatException('alone'),
    },
    playable: switch (json['playable']) {
      final v? => v as bool,
      _ => throw const FormatException('playable'),
    },
    narrator: switch (json['narrator']) {
      null => null,
      final v => v as String,
    },
    lengthMs: switch (json['lengthMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    leftMs: switch (json['leftMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    percent: switch (json['percent']) {
      null => null,
      final v => (v as num).toInt(),
    },
    latest: switch (json['latest']) {
      final v? => v as bool,
      _ => throw const FormatException('latest'),
    },
  );

  final String id;
  final bool alone;
  final bool playable;
  final String? narrator;
  final int? lengthMs;
  final int? leftMs;
  final int? percent;
  final bool latest;

  Json toJson() => {
    'id': id,
    'alone': alone,
    'playable': playable,
    if (narrator != null) 'narrator': narrator!,
    if (lengthMs != null) 'lengthMs': lengthMs!,
    if (leftMs != null) 'leftMs': leftMs!,
    if (percent != null) 'percent': percent!,
    'latest': latest,
  };
}

final class BookScreen {
  const BookScreen({required this.films});

  factory BookScreen.fromJson(Json json) => BookScreen(
    films: switch (json['films']) {
      final v? => [for (final e in v as List) BookFilm.fromJson(e as Json)],
      _ => throw const FormatException('films'),
    },
  );

  final List<BookFilm> films;

  Json toJson() => {
    'films': [for (final e in films) e.toJson()],
  };
}

final class BookSeries {
  const BookSeries({
    required this.id,
    required this.name_,
    this.number,
    required this.books,
  });

  factory BookSeries.fromJson(Json json) => BookSeries(
    id: switch (json['id']) {
      final v? => ProviderId.fromJson(v),
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    number: switch (json['number']) {
      null => null,
      final v => _number(v),
    },
    books: switch (json['books']) {
      final v? => [for (final e in v as List) ShelfBook.fromJson(e as Json)],
      _ => throw const FormatException('books'),
    },
  );

  final ProviderId id;
  final String name_;
  final double? number;
  final List<ShelfBook> books;

  Json toJson() => {
    'id': id.toJson(),
    'name': name_,
    if (number != null) 'number': number!,
    'books': [for (final e in books) e.toJson()],
  };
}

final class BookTrailer {
  const BookTrailer({required this.book, required this.work});

  factory BookTrailer.fromJson(Json json) => BookTrailer(
    book: switch (json['book']) {
      final v? => v as String,
      _ => throw const FormatException('book'),
    },
    work: switch (json['work']) {
      final v? => v as String,
      _ => throw const FormatException('work'),
    },
  );

  final String book;
  final String work;

  Json toJson() => {'book': book, 'work': work};
}

final class BookTrailers {
  const BookTrailers({required this.books});

  factory BookTrailers.fromJson(Json json) => BookTrailers(
    books: switch (json['books']) {
      final v? => [for (final e in v as List) BookTrailer.fromJson(e as Json)],
      _ => throw const FormatException('books'),
    },
  );

  final List<BookTrailer> books;

  Json toJson() => {
    'books': [for (final e in books) e.toJson()],
  };
}

final class BorrowedLoan {
  const BorrowedLoan({
    required this.id,
    required this.lender,
    required this.dueAt,
    required this.canRenew,
  });

  factory BorrowedLoan.fromJson(Json json) => BorrowedLoan(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    lender: switch (json['lender']) {
      final v? => v as String,
      _ => throw const FormatException('lender'),
    },
    dueAt: switch (json['dueAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('dueAt'),
    },
    canRenew: switch (json['canRenew']) {
      final v? => v as bool,
      _ => throw const FormatException('canRenew'),
    },
  );

  final String id;
  final String lender;
  final int dueAt;
  final bool canRenew;

  Json toJson() => {
    'id': id,
    'lender': lender,
    'dueAt': dueAt,
    'canRenew': canRenew,
  };
}

final class CardGrade {
  const CardGrade({
    required this.reviewId,
    required this.revision,
    required this.recalled,
    required this.operationId,
  });

  factory CardGrade.fromJson(Json json) => CardGrade(
    reviewId: switch (json['reviewId']) {
      final v? => v as String,
      _ => throw const FormatException('reviewId'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    recalled: switch (json['recalled']) {
      final v? => v as bool,
      _ => throw const FormatException('recalled'),
    },
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
  );

  final String reviewId;
  final int revision;
  final bool recalled;
  final String operationId;

  Json toJson() => {
    'reviewId': reviewId,
    'revision': revision,
    'recalled': recalled,
    'operationId': operationId,
  };
}

final class CardReview {
  const CardReview({
    required this.id,
    required this.revision,
    required this.streak,
    required this.dueAt,
    required this.due,
  });

  factory CardReview.fromJson(Json json) => CardReview(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    streak: switch (json['streak']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('streak'),
    },
    dueAt: switch (json['dueAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('dueAt'),
    },
    due: switch (json['due']) {
      final v? => v as bool,
      _ => throw const FormatException('due'),
    },
  );

  final String id;
  final int revision;
  final int streak;
  final int dueAt;
  final bool due;

  Json toJson() => {
    'id': id,
    'revision': revision,
    'streak': streak,
    'dueAt': dueAt,
    'due': due,
  };
}

final class CatalogProgress {
  const CatalogProgress({required this.done, required this.total});

  factory CatalogProgress.fromJson(Json json) => CatalogProgress(
    done: switch (json['done']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('done'),
    },
    total: switch (json['total']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('total'),
    },
  );

  final int done;
  final int total;

  Json toJson() => {'done': done, 'total': total};
}

enum CatchUpKind {
  recap('recap'),
  cast('cast'),
  quiz('quiz'),
  notes('notes'),
  cards('cards');

  const CatchUpKind(this.wire);
  final String wire;

  static CatchUpKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown CatchUpKind: $value'),
  );

  String toJson() => wire;
}

final class CatchUp {
  const CatchUp({required this.kind, required this.title, required this.body});

  factory CatchUp.fromJson(Json json) => CatchUp(
    kind: switch (json['kind']) {
      final v? => CatchUpKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
  );

  final CatchUpKind kind;
  final String title;
  final String body;

  Json toJson() => {'kind': kind.toJson(), 'title': title, 'body': body};
}

final class CatchUpAsk {
  const CatchUpAsk({required this.operationId});

  factory CatchUpAsk.fromJson(Json json) => CatchUpAsk(
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
  );

  final String operationId;

  Json toJson() => {'operationId': operationId};
}

final class CatchUpChapter {
  const CatchUpChapter({required this.number, required this.title});

  factory CatchUpChapter.fromJson(Json json) => CatchUpChapter(
    number: switch (json['number']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('number'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
  );

  final int number;
  final String title;

  Json toJson() => {'number': number, 'title': title};
}

final class CatchUpLine {
  const CatchUpLine({required this.text, required this.from});

  factory CatchUpLine.fromJson(Json json) => CatchUpLine(
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    from: switch (json['from']) {
      final v? => [for (final e in v as List) StudySource.fromJson(e as Json)],
      _ => throw const FormatException('from'),
    },
  );

  final String text;
  final List<StudySource> from;

  Json toJson() => {
    'text': text,
    'from': [for (final e in from) e.toJson()],
  };
}

final class CatchUpPerson {
  const CatchUpPerson({
    required this.name_,
    required this.text,
    required this.from,
  });

  factory CatchUpPerson.fromJson(Json json) => CatchUpPerson(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    from: switch (json['from']) {
      final v? => [for (final e in v as List) StudySource.fromJson(e as Json)],
      _ => throw const FormatException('from'),
    },
  );

  final String name_;
  final String text;
  final List<StudySource> from;

  Json toJson() => {
    'name': name_,
    'text': text,
    'from': [for (final e in from) e.toJson()],
  };
}

final class CatchUpPlace {
  const CatchUpPlace({required this.href, required this.offset, this.chapter});

  factory CatchUpPlace.fromJson(Json json) => CatchUpPlace(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String href;
  final int offset;
  final int? chapter;

  Json toJson() => {
    'href': href,
    'offset': offset,
    if (chapter != null) 'chapter': chapter!,
  };
}

final class CatchUpPlain {
  const CatchUpPlain({
    this.lastLines,
    required this.highlights,
    required this.notes,
    required this.chapters,
  });

  factory CatchUpPlain.fromJson(Json json) => CatchUpPlain(
    lastLines: switch (json['lastLines']) {
      null => null,
      final v => StudySource.fromJson(v as Json),
    },
    highlights: switch (json['highlights']) {
      final v? => [for (final e in v as List) StudySource.fromJson(e as Json)],
      _ => throw const FormatException('highlights'),
    },
    notes: switch (json['notes']) {
      final v? => [
        for (final e in v as List) CatchUpRemark.fromJson(e as Json),
      ],
      _ => throw const FormatException('notes'),
    },
    chapters: switch (json['chapters']) {
      final v? => [
        for (final e in v as List) CatchUpChapter.fromJson(e as Json),
      ],
      _ => throw const FormatException('chapters'),
    },
  );

  final StudySource? lastLines;
  final List<StudySource> highlights;
  final List<CatchUpRemark> notes;
  final List<CatchUpChapter> chapters;

  Json toJson() => {
    if (lastLines != null) 'lastLines': lastLines!.toJson(),
    'highlights': [for (final e in highlights) e.toJson()],
    'notes': [for (final e in notes) e.toJson()],
    'chapters': [for (final e in chapters) e.toJson()],
  };
}

final class CatchUpRemark {
  const CatchUpRemark({required this.text, required this.from});

  factory CatchUpRemark.fromJson(Json json) => CatchUpRemark(
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    from: switch (json['from']) {
      final v? => StudySource.fromJson(v as Json),
      _ => throw const FormatException('from'),
    },
  );

  final String text;
  final StudySource from;

  Json toJson() => {'text': text, 'from': from.toJson()};
}

enum CatchUpState {
  unasked('unasked'),
  making('making'),
  ready('ready'),
  none('none'),
  failed('failed');

  const CatchUpState(this.wire);
  final String wire;

  static CatchUpState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown CatchUpState: $value'),
  );

  String toJson() => wire;
}

final class CatchUpTold {
  const CatchUpTold({
    this.short,
    required this.now,
    required this.open,
    required this.present,
    required this.ideas,
    required this.path,
  });

  factory CatchUpTold.fromJson(Json json) => CatchUpTold(
    short: switch (json['short']) {
      null => null,
      final v => CatchUpLine.fromJson(v as Json),
    },
    now: switch (json['now']) {
      final v? => CatchUpLine.fromJson(v as Json),
      _ => throw const FormatException('now'),
    },
    open: switch (json['open']) {
      final v? => [for (final e in v as List) CatchUpLine.fromJson(e as Json)],
      _ => throw const FormatException('open'),
    },
    present: switch (json['present']) {
      final v? => [
        for (final e in v as List) CatchUpPerson.fromJson(e as Json),
      ],
      _ => throw const FormatException('present'),
    },
    ideas: switch (json['ideas']) {
      final v? => v as bool,
      _ => throw const FormatException('ideas'),
    },
    path: switch (json['path']) {
      final v? => [for (final e in v as List) CatchUpLine.fromJson(e as Json)],
      _ => throw const FormatException('path'),
    },
  );

  final CatchUpLine? short;
  final CatchUpLine now;
  final List<CatchUpLine> open;
  final List<CatchUpPerson> present;
  final bool ideas;
  final List<CatchUpLine> path;

  Json toJson() => {
    if (short != null) 'short': short!.toJson(),
    'now': now.toJson(),
    'open': [for (final e in open) e.toJson()],
    'present': [for (final e in present) e.toJson()],
    'ideas': ideas,
    'path': [for (final e in path) e.toJson()],
  };
}

final class Challenge {
  const Challenge({
    required this.kind,
    required this.prompt,
    required this.options,
    required this.correct,
    required this.source,
    required this.why,
    this.ai,
  });

  factory Challenge.fromJson(Json json) => Challenge(
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    prompt: switch (json['prompt']) {
      final v? => v as String,
      _ => throw const FormatException('prompt'),
    },
    options: switch (json['options']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('options'),
    },
    correct: switch (json['correct']) {
      final v? => [for (final e in v as List) (e as num).toInt()],
      _ => throw const FormatException('correct'),
    },
    source: switch (json['source']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('source'),
    },
    why: switch (json['why']) {
      final v? => v as String,
      _ => throw const FormatException('why'),
    },
    ai: switch (json['ai']) {
      null => null,
      final v => v as bool,
    },
  );

  final String kind;
  final String prompt;
  final List<String> options;
  final List<int> correct;
  final int source;
  final String why;
  final bool? ai;

  Json toJson() => {
    'kind': kind,
    'prompt': prompt,
    'options': options,
    'correct': correct,
    'source': source,
    'why': why,
    if (ai != null) 'ai': ai!,
  };
}

enum ChapterCompleteInputMode {
  page('page'),
  focus('focus'),
  listen('listen'),
  tv('tv');

  const ChapterCompleteInputMode(this.wire);
  final String wire;

  static ChapterCompleteInputMode fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown ChapterCompleteInputMode: $value'),
  );

  String toJson() => wire;
}

final class ChapterCompleteInput {
  const ChapterCompleteInput({required this.href, required this.mode});

  factory ChapterCompleteInput.fromJson(Json json) => ChapterCompleteInput(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    mode: switch (json['mode']) {
      final v? => ChapterCompleteInputMode.fromJson(v),
      _ => throw const FormatException('mode'),
    },
  );

  final String href;
  final ChapterCompleteInputMode mode;

  Json toJson() => {'href': href, 'mode': mode.toJson()};
}

final class ChapterCorrection {
  const ChapterCorrection({
    required this.version,
    required this.revision,
    required this.kind,
    this.chapter,
    this.title,
    this.startMs,
  });

  factory ChapterCorrection.fromJson(Json json) => ChapterCorrection(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    kind: switch (json['kind']) {
      final v? => ChapterCorrectionKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    startMs: switch (json['startMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String version;
  final int revision;
  final ChapterCorrectionKind kind;
  final int? chapter;
  final String? title;
  final int? startMs;

  Json toJson() => {
    'version': version,
    'revision': revision,
    'kind': kind.toJson(),
    if (chapter != null) 'chapter': chapter!,
    if (title != null) 'title': title!,
    if (startMs != null) 'startMs': startMs!,
  };
}

enum ChapterCorrectionKind {
  title('title'),
  start('start'),
  remove('remove'),
  undo('undo');

  const ChapterCorrectionKind(this.wire);
  final String wire;

  static ChapterCorrectionKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown ChapterCorrectionKind: $value'),
  );

  String toJson() => wire;
}

final class ChapterDebrief {
  const ChapterDebrief({
    required this.chapter,
    this.moments,
    this.met,
    this.notes,
  });

  factory ChapterDebrief.fromJson(Json json) => ChapterDebrief(
    chapter: switch (json['chapter']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('chapter'),
    },
    moments: switch (json['moments']) {
      null => null,
      final v => [for (final e in v as List) DebriefMoment.fromJson(e as Json)],
    },
    met: switch (json['met']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    notes: switch (json['notes']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int chapter;
  final List<DebriefMoment>? moments;
  final List<String>? met;
  final int? notes;

  Json toJson() => {
    'chapter': chapter,
    if (moments != null) 'moments': [for (final e in moments!) e.toJson()],
    if (met != null) 'met': met!,
    if (notes != null) 'notes': notes!,
  };
}

final class ChapterMarkup {
  const ChapterMarkup({required this.href, required this.marks});

  factory ChapterMarkup.fromJson(Json json) => ChapterMarkup(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    marks: switch (json['marks']) {
      final v? => [for (final e in v as List) ReadingMark.fromJson(e as Json)],
      _ => throw const FormatException('marks'),
    },
  );

  final String href;
  final List<ReadingMark> marks;

  Json toJson() => {
    'href': href,
    'marks': [for (final e in marks) e.toJson()],
  };
}

final class ChapterMusic {
  const ChapterMusic({required this.href, required this.music});

  factory ChapterMusic.fromJson(Json json) => ChapterMusic(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    music: switch (json['music']) {
      final v? => MusicChoice.fromJson(v as Json),
      _ => throw const FormatException('music'),
    },
  );

  final String href;
  final MusicChoice music;

  Json toJson() => {'href': href, 'music': music.toJson()};
}

enum ChapterPeopleState {
  known('known'),
  nobody('nobody'),
  unsure('unsure');

  const ChapterPeopleState(this.wire);
  final String wire;

  static ChapterPeopleState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ChapterPeopleState: $value'),
  );

  String toJson() => wire;
}

final class ChapterPeople {
  const ChapterPeople({required this.state, required this.people});

  factory ChapterPeople.fromJson(Json json) => ChapterPeople(
    state: switch (json['state']) {
      final v? => ChapterPeopleState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    people: switch (json['people']) {
      final v? => [
        for (final e in v as List) ChapterPerson.fromJson(e as Json),
      ],
      _ => throw const FormatException('people'),
    },
  );

  final ChapterPeopleState state;
  final List<ChapterPerson> people;

  Json toJson() => {
    'state': state.toJson(),
    'people': [for (final e in people) e.toJson()],
  };
}

final class ChapterPerson {
  const ChapterPerson({
    required this.name_,
    required this.quote,
    required this.href,
    required this.start,
    required this.end,
    required this.here,
  });

  factory ChapterPerson.fromJson(Json json) => ChapterPerson(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    here: switch (json['here']) {
      final v? => v as bool,
      _ => throw const FormatException('here'),
    },
  );

  final String name_;
  final String quote;
  final String href;
  final int start;
  final int end;
  final bool here;

  Json toJson() => {
    'name': name_,
    'quote': quote,
    'href': href,
    'start': start,
    'end': end,
    'here': here,
  };
}

final class ChapterQuestion {
  const ChapterQuestion({
    required this.id,
    required this.chapter,
    required this.text,
    required this.choices,
  });

  factory ChapterQuestion.fromJson(Json json) => ChapterQuestion(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    chapter: switch (json['chapter']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('chapter'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    choices: switch (json['choices']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('choices'),
    },
  );

  final String id;
  final int chapter;
  final String text;
  final List<String> choices;

  Json toJson() => {
    'id': id,
    'chapter': chapter,
    'text': text,
    'choices': choices,
  };
}

final class ChapterQuestionAnswer {
  const ChapterQuestionAnswer({this.choice});

  factory ChapterQuestionAnswer.fromJson(Json json) => ChapterQuestionAnswer(
    choice: switch (json['choice']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int? choice;

  Json toJson() => {if (choice != null) 'choice': choice!};
}

final class ChapterQuestionBack {
  const ChapterQuestionBack({
    required this.id,
    required this.chapter,
    required this.thought,
    required this.text,
    required this.quote,
  });

  factory ChapterQuestionBack.fromJson(Json json) => ChapterQuestionBack(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    chapter: switch (json['chapter']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('chapter'),
    },
    thought: switch (json['thought']) {
      final v? => v as String,
      _ => throw const FormatException('thought'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    quote: switch (json['quote']) {
      final v? => StudySource.fromJson(v as Json),
      _ => throw const FormatException('quote'),
    },
  );

  final String id;
  final int chapter;
  final String thought;
  final String text;
  final StudySource quote;

  Json toJson() => {
    'id': id,
    'chapter': chapter,
    'thought': thought,
    'text': text,
    'quote': quote.toJson(),
  };
}

final class ChapterQuestionShown {
  const ChapterQuestionShown({required this.operationId});

  factory ChapterQuestionShown.fromJson(Json json) => ChapterQuestionShown(
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
  );

  final String operationId;

  Json toJson() => {'operationId': operationId};
}

final class ChapterQuestions {
  const ChapterQuestions({this.ask, this.back});

  factory ChapterQuestions.fromJson(Json json) => ChapterQuestions(
    ask: switch (json['ask']) {
      null => null,
      final v => ChapterQuestion.fromJson(v as Json),
    },
    back: switch (json['back']) {
      null => null,
      final v => ChapterQuestionBack.fromJson(v as Json),
    },
  );

  final ChapterQuestion? ask;
  final ChapterQuestionBack? back;

  Json toJson() => {
    if (ask != null) 'ask': ask!.toJson(),
    if (back != null) 'back': back!.toJson(),
  };
}

final class Checkpoint {
  const Checkpoint({
    required this.href,
    required this.offset,
    required this.revision,
    this.savedBy,
    this.savedAt,
    this.estimate,
    this.library,
  });

  factory Checkpoint.fromJson(Json json) => Checkpoint(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    savedBy: switch (json['savedBy']) {
      null => null,
      final v => v as String,
    },
    savedAt: switch (json['savedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    estimate: switch (json['estimate']) {
      null => null,
      final v => v as bool,
    },
    library: switch (json['library']) {
      null => null,
      final v => LibraryPlace.fromJson(v as Json),
    },
  );

  final String href;
  final int offset;
  final int revision;
  final String? savedBy;
  final int? savedAt;
  final bool? estimate;
  final LibraryPlace? library;

  Json toJson() => {
    'href': href,
    'offset': offset,
    'revision': revision,
    if (savedBy != null) 'savedBy': savedBy!,
    if (savedAt != null) 'savedAt': savedAt!,
    if (estimate != null) 'estimate': estimate!,
    if (library != null) 'library': library!.toJson(),
  };
}

final class CheckpointRecoveryCode {
  const CheckpointRecoveryCode({required this.code, required this.expiresAt});

  factory CheckpointRecoveryCode.fromJson(Json json) => CheckpointRecoveryCode(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
  );

  final String code;
  final int expiresAt;

  Json toJson() => {'code': code, 'expiresAt': expiresAt};
}

final class CheckpointRecoveryInput {
  const CheckpointRecoveryInput({required this.code});

  factory CheckpointRecoveryInput.fromJson(Json json) =>
      CheckpointRecoveryInput(
        code: switch (json['code']) {
          final v? => v as String,
          _ => throw const FormatException('code'),
        },
      );

  final String code;

  Json toJson() => {'code': code};
}

final class CheckpointRecoveryPreview {
  const CheckpointRecoveryPreview({
    required this.sourceGeneration,
    required this.href,
    required this.offset,
  });

  factory CheckpointRecoveryPreview.fromJson(Json json) =>
      CheckpointRecoveryPreview(
        sourceGeneration: switch (json['sourceGeneration']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('sourceGeneration'),
        },
        href: switch (json['href']) {
          final v? => v as String,
          _ => throw const FormatException('href'),
        },
        offset: switch (json['offset']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('offset'),
        },
      );

  final int sourceGeneration;
  final String href;
  final int offset;

  Json toJson() => {
    'sourceGeneration': sourceGeneration,
    'href': href,
    'offset': offset,
  };
}

final class CheckpointRequest {
  const CheckpointRequest({
    required this.href,
    required this.offset,
    this.device,
  });

  factory CheckpointRequest.fromJson(Json json) => CheckpointRequest(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    device: switch (json['device']) {
      null => null,
      final v => v as String,
    },
  );

  final String href;
  final int offset;
  final String? device;

  Json toJson() => {
    'href': href,
    'offset': offset,
    if (device != null) 'device': device!,
  };
}

final class ClaimRequest {
  const ClaimRequest({required this.code, required this.name_, this.remember});

  factory ClaimRequest.fromJson(Json json) => ClaimRequest(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    remember: switch (json['remember']) {
      null => null,
      final v => v as bool,
    },
  );

  final String code;
  final String name_;
  final bool? remember;

  Json toJson() => {
    'code': code,
    'name': name_,
    if (remember != null) 'remember': remember!,
  };
}

enum CompletedChapterMode {
  page('page'),
  focus('focus'),
  listen('listen'),
  tv('tv'),
  coverage('coverage');

  const CompletedChapterMode(this.wire);
  final String wire;

  static CompletedChapterMode fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown CompletedChapterMode: $value'),
  );

  String toJson() => wire;
}

final class CompletedChapter {
  const CompletedChapter({
    required this.href,
    required this.at,
    required this.mode,
  });

  factory CompletedChapter.fromJson(Json json) => CompletedChapter(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    mode: switch (json['mode']) {
      final v? => CompletedChapterMode.fromJson(v),
      _ => throw const FormatException('mode'),
    },
  );

  final String href;
  final int at;
  final CompletedChapterMode mode;

  Json toJson() => {'href': href, 'at': at, 'mode': mode.toJson()};
}

final class CompletedChapters {
  const CompletedChapters({required this.chapters});

  factory CompletedChapters.fromJson(Json json) => CompletedChapters(
    chapters: switch (json['chapters']) {
      final v? => [
        for (final e in v as List) CompletedChapter.fromJson(e as Json),
      ],
      _ => throw const FormatException('chapters'),
    },
  );

  final List<CompletedChapter> chapters;

  Json toJson() => {
    'chapters': [for (final e in chapters) e.toJson()],
  };
}

final class ConsentChange {
  const ConsentChange({this.perTask, this.daily, this.revision});

  factory ConsentChange.fromJson(Json json) => ConsentChange(
    perTask: switch (json['perTask']) {
      null => null,
      final v => (v as num).toInt(),
    },
    daily: switch (json['daily']) {
      null => null,
      final v => (v as num).toInt(),
    },
    revision: switch (json['revision']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int? perTask;
  final int? daily;
  final int? revision;

  Json toJson() => {
    if (perTask != null) 'perTask': perTask!,
    if (daily != null) 'daily': daily!,
    if (revision != null) 'revision': revision!,
  };
}

final class ConsentTerms {
  const ConsentTerms({
    required this.provider,
    required this.label,
    required this.recipients,
    required this.dataHandling,
    required this.cost,
    required this.keysPage,
    this.metered,
    this.limitsPage,
    this.currency,
    this.defaults,
    this.consent,
  });

  factory ConsentTerms.fromJson(Json json) => ConsentTerms(
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    recipients: switch (json['recipients']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('recipients'),
    },
    dataHandling: switch (json['dataHandling']) {
      final v? => v as String,
      _ => throw const FormatException('dataHandling'),
    },
    cost: switch (json['cost']) {
      final v? => v as String,
      _ => throw const FormatException('cost'),
    },
    keysPage: switch (json['keysPage']) {
      final v? => v as String,
      _ => throw const FormatException('keysPage'),
    },
    metered: switch (json['metered']) {
      null => null,
      final v => v as bool,
    },
    limitsPage: switch (json['limitsPage']) {
      null => null,
      final v => v as String,
    },
    currency: switch (json['currency']) {
      null => null,
      final v => v as String,
    },
    defaults: switch (json['defaults']) {
      null => null,
      final v => SpendBounds.fromJson(v as Json),
    },
    consent: switch (json['consent']) {
      null => null,
      final v => SpendConsent.fromJson(v as Json),
    },
  );

  final String provider;
  final String label;
  final List<String> recipients;
  final String dataHandling;
  final String cost;
  final String keysPage;
  final bool? metered;
  final String? limitsPage;
  final String? currency;
  final SpendBounds? defaults;
  final SpendConsent? consent;

  Json toJson() => {
    'provider': provider,
    'label': label,
    'recipients': recipients,
    'dataHandling': dataHandling,
    'cost': cost,
    'keysPage': keysPage,
    if (metered != null) 'metered': metered!,
    if (limitsPage != null) 'limitsPage': limitsPage!,
    if (currency != null) 'currency': currency!,
    if (defaults != null) 'defaults': defaults!.toJson(),
    if (consent != null) 'consent': consent!.toJson(),
  };
}

enum ContainerEngineKind {
  podman('podman'),
  docker('docker');

  const ContainerEngineKind(this.wire);
  final String wire;

  static ContainerEngineKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ContainerEngineKind: $value'),
  );

  String toJson() => wire;
}

final class ContainerEngine {
  const ContainerEngine({
    required this.kind,
    required this.version,
    required this.rootless,
    required this.virtualMachine,
  });

  factory ContainerEngine.fromJson(Json json) => ContainerEngine(
    kind: switch (json['kind']) {
      final v? => ContainerEngineKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    rootless: switch (json['rootless']) {
      final v? => v as bool,
      _ => throw const FormatException('rootless'),
    },
    virtualMachine: switch (json['virtualMachine']) {
      final v? => v as bool,
      _ => throw const FormatException('virtualMachine'),
    },
  );

  final ContainerEngineKind kind;
  final String version;
  final bool rootless;
  final bool virtualMachine;

  Json toJson() => {
    'kind': kind.toJson(),
    'version': version,
    'rootless': rootless,
    'virtualMachine': virtualMachine,
  };
}

final class ContentsEntry {
  const ContentsEntry({
    required this.title,
    required this.depth,
    required this.href,
    required this.offset,
  });

  factory ContentsEntry.fromJson(Json json) => ContentsEntry(
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    depth: switch (json['depth']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('depth'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
  );

  final String title;
  final int depth;
  final String href;
  final int offset;

  Json toJson() => {
    'title': title,
    'depth': depth,
    'href': href,
    'offset': offset,
  };
}

final class CopyFetch {
  const CopyFetch({
    required this.done,
    required this.total,
    this.reason,
    this.advice,
  });

  factory CopyFetch.fromJson(Json json) => CopyFetch(
    done: switch (json['done']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('done'),
    },
    total: switch (json['total']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('total'),
    },
    reason: switch (json['reason']) {
      null => null,
      final v => v as String,
    },
    advice: switch (json['advice']) {
      null => null,
      final v => v as String,
    },
  );

  final int done;
  final int total;
  final String? reason;
  final String? advice;

  Json toJson() => {
    'done': done,
    'total': total,
    if (reason != null) 'reason': reason!,
    if (advice != null) 'advice': advice!,
  };
}

final class CopyProblem {
  const CopyProblem({
    required this.reason,
    required this.advice,
    required this.since,
  });

  factory CopyProblem.fromJson(Json json) => CopyProblem(
    reason: switch (json['reason']) {
      final v? => v as String,
      _ => throw const FormatException('reason'),
    },
    advice: switch (json['advice']) {
      final v? => v as String,
      _ => throw const FormatException('advice'),
    },
    since: switch (json['since']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('since'),
    },
  );

  final String reason;
  final String advice;
  final int since;

  Json toJson() => {'reason': reason, 'advice': advice, 'since': since};
}

final class CopyProgress {
  const CopyProgress({required this.done, required this.total});

  factory CopyProgress.fromJson(Json json) => CopyProgress(
    done: switch (json['done']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('done'),
    },
    total: switch (json['total']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('total'),
    },
  );

  final int done;
  final int total;

  Json toJson() => {'done': done, 'total': total};
}

final class CorrectedChapters {
  const CorrectedChapters({
    required this.version,
    required this.revision,
    required this.chapters,
  });

  factory CorrectedChapters.fromJson(Json json) => CorrectedChapters(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    chapters: switch (json['chapters']) {
      final v? => [
        for (final e in v as List) AudiobookChapter.fromJson(e as Json),
      ],
      _ => throw const FormatException('chapters'),
    },
  );

  final String version;
  final int revision;
  final List<AudiobookChapter> chapters;

  Json toJson() => {
    'version': version,
    'revision': revision,
    'chapters': [for (final e in chapters) e.toJson()],
  };
}

enum CoverBookStatus {
  unread('unread'),
  reading('reading'),
  finished('finished');

  const CoverBookStatus(this.wire);
  final String wire;

  static CoverBookStatus fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown CoverBookStatus: $value'),
  );

  String toJson() => wire;
}

enum CoverBookCoverState {
  none('none'),
  replaced('replaced'),
  original('original');

  const CoverBookCoverState(this.wire);
  final String wire;

  static CoverBookCoverState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown CoverBookCoverState: $value'),
  );

  String toJson() => wire;
}

final class CoverBook {
  const CoverBook({
    required this.id,
    required this.title,
    this.author,
    required this.status,
    this.progressPercent,
    this.coverState,
  });

  factory CoverBook.fromJson(Json json) => CoverBook(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    author: switch (json['author']) {
      null => null,
      final v => v as String,
    },
    status: switch (json['status']) {
      final v? => CoverBookStatus.fromJson(v),
      _ => throw const FormatException('status'),
    },
    progressPercent: switch (json['progressPercent']) {
      null => null,
      final v => (v as num).toInt(),
    },
    coverState: switch (json['coverState']) {
      null => null,
      final v => CoverBookCoverState.fromJson(v),
    },
  );

  final String id;
  final String title;
  final String? author;
  final CoverBookStatus status;
  final int? progressPercent;
  final CoverBookCoverState? coverState;

  Json toJson() => {
    'id': id,
    'title': title,
    if (author != null) 'author': author!,
    'status': status.toJson(),
    if (progressPercent != null) 'progressPercent': progressPercent!,
    if (coverState != null) 'coverState': coverState!.toJson(),
  };
}

final class CoverChoice {
  const CoverChoice({required this.original});

  factory CoverChoice.fromJson(Json json) => CoverChoice(
    original: switch (json['original']) {
      final v? => v as bool,
      _ => throw const FormatException('original'),
    },
  );

  final bool original;

  Json toJson() => {'original': original};
}

final class CreateMetadataBatchRequest {
  const CreateMetadataBatchRequest({
    required this.operationId,
    required this.items,
    this.recipe,
    this.language,
    this.visibility,
    this.providerId,
    this.consent,
    this.remoteConsent,
  });

  factory CreateMetadataBatchRequest.fromJson(Json json) =>
      CreateMetadataBatchRequest(
        operationId: switch (json['operationId']) {
          final v? => v as String,
          _ => throw const FormatException('operationId'),
        },
        items: switch (json['items']) {
          final v? => [
            for (final e in v as List)
              MetadataSelectionItem.fromJson(e as Json),
          ],
          _ => throw const FormatException('items'),
        },
        recipe: switch (json['recipe']) {
          null => null,
          final v => v as String,
        },
        language: switch (json['language']) {
          null => null,
          final v => v as String,
        },
        visibility: switch (json['visibility']) {
          null => null,
          final v => v as Object,
        },
        providerId: switch (json['providerId']) {
          null => null,
          final v => v as String,
        },
        consent: switch (json['consent']) {
          null => null,
          final v => v as bool,
        },
        remoteConsent: switch (json['remoteConsent']) {
          null => null,
          final v => v as bool,
        },
      );

  final String operationId;
  final List<MetadataSelectionItem> items;
  final String? recipe;
  final String? language;
  final Object? visibility;
  final String? providerId;
  final bool? consent;
  final bool? remoteConsent;

  Json toJson() => {
    'operationId': operationId,
    'items': [for (final e in items) e.toJson()],
    if (recipe != null) 'recipe': recipe!,
    if (language != null) 'language': language!,
    if (visibility != null) 'visibility': visibility!,
    if (providerId != null) 'providerId': providerId!,
    if (consent != null) 'consent': consent!,
    if (remoteConsent != null) 'remoteConsent': remoteConsent!,
  };
}

final class CreateMetadataScheduleRequest {
  const CreateMetadataScheduleRequest({
    required this.items,
    required this.rule,
    required this.localTime,
    this.dayOfWeek,
    this.runAtUtc,
    required this.zoneId,
    this.recipe,
    this.language,
    this.visibility,
    this.providerId,
    this.consent,
    this.remoteConsent,
  });

  factory CreateMetadataScheduleRequest.fromJson(Json json) =>
      CreateMetadataScheduleRequest(
        items: switch (json['items']) {
          final v? => [
            for (final e in v as List)
              MetadataSelectionItem.fromJson(e as Json),
          ],
          _ => throw const FormatException('items'),
        },
        rule: switch (json['rule']) {
          final v? => v as Object,
          _ => throw const FormatException('rule'),
        },
        localTime: switch (json['localTime']) {
          final v? => v as String,
          _ => throw const FormatException('localTime'),
        },
        dayOfWeek: switch (json['dayOfWeek']) {
          null => null,
          final v => (v as num).toInt(),
        },
        runAtUtc: switch (json['runAtUtc']) {
          null => null,
          final v => (v as num).toInt(),
        },
        zoneId: switch (json['zoneId']) {
          final v? => v as String,
          _ => throw const FormatException('zoneId'),
        },
        recipe: switch (json['recipe']) {
          null => null,
          final v => v as String,
        },
        language: switch (json['language']) {
          null => null,
          final v => v as String,
        },
        visibility: switch (json['visibility']) {
          null => null,
          final v => v as Object,
        },
        providerId: switch (json['providerId']) {
          null => null,
          final v => v as String,
        },
        consent: switch (json['consent']) {
          null => null,
          final v => v as bool,
        },
        remoteConsent: switch (json['remoteConsent']) {
          null => null,
          final v => v as bool,
        },
      );

  final List<MetadataSelectionItem> items;
  final Object rule;
  final String localTime;
  final int? dayOfWeek;
  final int? runAtUtc;
  final String zoneId;
  final String? recipe;
  final String? language;
  final Object? visibility;
  final String? providerId;
  final bool? consent;
  final bool? remoteConsent;

  Json toJson() => {
    'items': [for (final e in items) e.toJson()],
    'rule': rule,
    'localTime': localTime,
    if (dayOfWeek != null) 'dayOfWeek': dayOfWeek!,
    if (runAtUtc != null) 'runAtUtc': runAtUtc!,
    'zoneId': zoneId,
    if (recipe != null) 'recipe': recipe!,
    if (language != null) 'language': language!,
    if (visibility != null) 'visibility': visibility!,
    if (providerId != null) 'providerId': providerId!,
    if (consent != null) 'consent': consent!,
    if (remoteConsent != null) 'remoteConsent': remoteConsent!,
  };
}

final class CredentialInput {
  const CredentialInput({required this.secret, this.label, this.username});

  factory CredentialInput.fromJson(Json json) => CredentialInput(
    secret: switch (json['secret']) {
      final v? => v as String,
      _ => throw const FormatException('secret'),
    },
    label: switch (json['label']) {
      null => null,
      final v => v as String,
    },
    username: switch (json['username']) {
      null => null,
      final v => v as String,
    },
  );

  final String secret;
  final String? label;
  final String? username;

  Json toJson() => {
    'secret': secret,
    if (label != null) 'label': label!,
    if (username != null) 'username': username!,
  };
}

final class CredentialList {
  const CredentialList({required this.slots, required this.credentials});

  factory CredentialList.fromJson(Json json) => CredentialList(
    slots: switch (json['slots']) {
      final v? => [
        for (final e in v as List) CredentialSlot.fromJson(e as Json),
      ],
      _ => throw const FormatException('slots'),
    },
    credentials: switch (json['credentials']) {
      final v? => [
        for (final e in v as List) CredentialStatus.fromJson(e as Json),
      ],
      _ => throw const FormatException('credentials'),
    },
  );

  final List<CredentialSlot> slots;
  final List<CredentialStatus> credentials;

  Json toJson() => {
    'slots': [for (final e in slots) e.toJson()],
    'credentials': [for (final e in credentials) e.toJson()],
  };
}

enum CredentialSlotKind {
  library('library'),
  intelligence('intelligence');

  const CredentialSlotKind(this.wire);
  final String wire;

  static CredentialSlotKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown CredentialSlotKind: $value'),
  );

  String toJson() => wire;
}

enum CredentialSlotMethod {
  apiKey('api_key'),
  oauth('oauth'),
  passwordExchange('password_exchange'),
  token('token');

  const CredentialSlotMethod(this.wire);
  final String wire;

  static CredentialSlotMethod fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown CredentialSlotMethod: $value'),
  );

  String toJson() => wire;
}

final class CredentialSlot {
  const CredentialSlot({
    required this.kind,
    required this.provider,
    required this.method,
    required this.title,
  });

  factory CredentialSlot.fromJson(Json json) => CredentialSlot(
    kind: switch (json['kind']) {
      final v? => CredentialSlotKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    method: switch (json['method']) {
      final v? => CredentialSlotMethod.fromJson(v),
      _ => throw const FormatException('method'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
  );

  final CredentialSlotKind kind;
  final String provider;
  final CredentialSlotMethod method;
  final String title;

  Json toJson() => {
    'kind': kind.toJson(),
    'provider': provider,
    'method': method.toJson(),
    'title': title,
  };
}

enum CredentialStatusKind {
  library('library'),
  intelligence('intelligence');

  const CredentialStatusKind(this.wire);
  final String wire;

  static CredentialStatusKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown CredentialStatusKind: $value'),
  );

  String toJson() => wire;
}

enum CredentialStatusMethod {
  apiKey('api_key'),
  oauth('oauth'),
  passwordExchange('password_exchange'),
  token('token');

  const CredentialStatusMethod(this.wire);
  final String wire;

  static CredentialStatusMethod fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown CredentialStatusMethod: $value'),
  );

  String toJson() => wire;
}

enum CredentialStatusState {
  linked('linked'),
  needsRelink('needs_relink'),
  expired('expired');

  const CredentialStatusState(this.wire);
  final String wire;

  static CredentialStatusState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown CredentialStatusState: $value'),
  );

  String toJson() => wire;
}

final class CredentialStatus {
  const CredentialStatus({
    required this.handle,
    required this.kind,
    required this.provider,
    required this.method,
    required this.title,
    this.label,
    required this.state,
    this.expiresAt,
    required this.createdAt,
    required this.updatedAt,
    this.lastUsedAt,
  });

  factory CredentialStatus.fromJson(Json json) => CredentialStatus(
    handle: switch (json['handle']) {
      final v? => v as String,
      _ => throw const FormatException('handle'),
    },
    kind: switch (json['kind']) {
      final v? => CredentialStatusKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    method: switch (json['method']) {
      final v? => CredentialStatusMethod.fromJson(v),
      _ => throw const FormatException('method'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    label: switch (json['label']) {
      null => null,
      final v => v as String,
    },
    state: switch (json['state']) {
      final v? => CredentialStatusState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    expiresAt: switch (json['expiresAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
    lastUsedAt: switch (json['lastUsedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String handle;
  final CredentialStatusKind kind;
  final String provider;
  final CredentialStatusMethod method;
  final String title;
  final String? label;
  final CredentialStatusState state;
  final int? expiresAt;
  final int createdAt;
  final int updatedAt;
  final int? lastUsedAt;

  Json toJson() => {
    'handle': handle,
    'kind': kind.toJson(),
    'provider': provider,
    'method': method.toJson(),
    'title': title,
    if (label != null) 'label': label!,
    'state': state.toJson(),
    if (expiresAt != null) 'expiresAt': expiresAt!,
    'createdAt': createdAt,
    'updatedAt': updatedAt,
    if (lastUsedAt != null) 'lastUsedAt': lastUsedAt!,
  };
}

final class CuratorGrant {
  const CuratorGrant({
    required this.id,
    required this.name_,
    required this.curator,
  });

  factory CuratorGrant.fromJson(Json json) => CuratorGrant(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    curator: switch (json['curator']) {
      final v? => v as bool,
      _ => throw const FormatException('curator'),
    },
  );

  final String id;
  final String name_;
  final bool curator;

  Json toJson() => {'id': id, 'name': name_, 'curator': curator};
}

final class CuratorGrantUpdate {
  const CuratorGrantUpdate({required this.curator});

  factory CuratorGrantUpdate.fromJson(Json json) => CuratorGrantUpdate(
    curator: switch (json['curator']) {
      final v? => v as bool,
      _ => throw const FormatException('curator'),
    },
  );

  final bool curator;

  Json toJson() => {'curator': curator};
}

final class DebriefMoment {
  const DebriefMoment({
    required this.kind,
    required this.title,
    this.written,
    required this.quote,
    this.shown,
    required this.href,
    required this.start,
    required this.end,
    this.names,
  });

  factory DebriefMoment.fromJson(Json json) => DebriefMoment(
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    written: switch (json['written']) {
      null => null,
      final v => v as String,
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    shown: switch (json['shown']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    names: switch (json['names']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final String kind;
  final String title;
  final String? written;
  final String quote;
  final String? shown;
  final String href;
  final int start;
  final int end;
  final List<String>? names;

  Json toJson() => {
    'kind': kind,
    'title': title,
    if (written != null) 'written': written!,
    'quote': quote,
    if (shown != null) 'shown': shown!,
    'href': href,
    'start': start,
    'end': end,
    if (names != null) 'names': names!,
  };
}

final class DeletedScheduleView {
  const DeletedScheduleView({
    required this.id,
    required this.deleted,
    required this.activeJobs,
  });

  factory DeletedScheduleView.fromJson(Json json) => DeletedScheduleView(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    deleted: switch (json['deleted']) {
      final v? => v as bool,
      _ => throw const FormatException('deleted'),
    },
    activeJobs: switch (json['activeJobs']) {
      final v? => [
        for (final e in v as List) MetadataJobSummary.fromJson(e as Json),
      ],
      _ => throw const FormatException('activeJobs'),
    },
  );

  final String id;
  final bool deleted;
  final List<MetadataJobSummary> activeJobs;

  Json toJson() => {
    'id': id,
    'deleted': deleted,
    'activeJobs': [for (final e in activeJobs) e.toJson()],
  };
}

final class DevelopmentMode {
  const DevelopmentMode({required this.on, this.until, required this.fixed});

  factory DevelopmentMode.fromJson(Json json) => DevelopmentMode(
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
    until: switch (json['until']) {
      null => null,
      final v => (v as num).toInt(),
    },
    fixed: switch (json['fixed']) {
      final v? => v as bool,
      _ => throw const FormatException('fixed'),
    },
  );

  final bool on;
  final int? until;
  final bool fixed;

  Json toJson() => {
    'on': on,
    if (until != null) 'until': until!,
    'fixed': fixed,
  };
}

enum DeviceActionKind {
  opened('opened'),
  closed('closed'),
  tapped('tapped'),
  requested('requested'),
  searched('searched'),
  spoke('spoke');

  const DeviceActionKind(this.wire);
  final String wire;

  static DeviceActionKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown DeviceActionKind: $value'),
  );

  String toJson() => wire;
}

final class DeviceName {
  const DeviceName({required this.name_});

  factory DeviceName.fromJson(Json json) => DeviceName(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
  );

  final String name_;

  Json toJson() => {'name': name_};
}

final class DeviceReport {
  const DeviceReport({
    required this.kind,
    required this.at,
    this.trace,
    this.span,
    this.screen,
    this.errorType,
    this.stack,
    this.durationMs,
    this.shown,
    this.slow,
    this.frozen,
    this.longestMs,
    this.route,
    this.status,
    this.connectMs,
    this.firstSoundMs,
    this.dropouts,
    this.routeChanges,
    this.action,
    this.target,
    this.book,
    this.text,
  });

  factory DeviceReport.fromJson(Json json) => DeviceReport(
    kind: switch (json['kind']) {
      final v? => DeviceReportKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    trace: switch (json['trace']) {
      null => null,
      final v => v as String,
    },
    span: switch (json['span']) {
      null => null,
      final v => v as String,
    },
    screen: switch (json['screen']) {
      null => null,
      final v => v as String,
    },
    errorType: switch (json['errorType']) {
      null => null,
      final v => v as String,
    },
    stack: switch (json['stack']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    durationMs: switch (json['durationMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    shown: switch (json['shown']) {
      null => null,
      final v => (v as num).toInt(),
    },
    slow: switch (json['slow']) {
      null => null,
      final v => (v as num).toInt(),
    },
    frozen: switch (json['frozen']) {
      null => null,
      final v => (v as num).toInt(),
    },
    longestMs: switch (json['longestMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    route: switch (json['route']) {
      null => null,
      final v => v as String,
    },
    status: switch (json['status']) {
      null => null,
      final v => (v as num).toInt(),
    },
    connectMs: switch (json['connectMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    firstSoundMs: switch (json['firstSoundMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    dropouts: switch (json['dropouts']) {
      null => null,
      final v => (v as num).toInt(),
    },
    routeChanges: switch (json['routeChanges']) {
      null => null,
      final v => (v as num).toInt(),
    },
    action: switch (json['action']) {
      null => null,
      final v => DeviceActionKind.fromJson(v),
    },
    target: switch (json['target']) {
      null => null,
      final v => v as String,
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    text: switch (json['text']) {
      null => null,
      final v => v as String,
    },
  );

  final DeviceReportKind kind;
  final int at;
  final String? trace;
  final String? span;
  final String? screen;
  final String? errorType;
  final List<String>? stack;
  final int? durationMs;
  final int? shown;
  final int? slow;
  final int? frozen;
  final int? longestMs;
  final String? route;
  final int? status;
  final int? connectMs;
  final int? firstSoundMs;
  final int? dropouts;
  final int? routeChanges;
  final DeviceActionKind? action;
  final String? target;
  final String? book;
  final String? text;

  Json toJson() => {
    'kind': kind.toJson(),
    'at': at,
    if (trace != null) 'trace': trace!,
    if (span != null) 'span': span!,
    if (screen != null) 'screen': screen!,
    if (errorType != null) 'errorType': errorType!,
    if (stack != null) 'stack': stack!,
    if (durationMs != null) 'durationMs': durationMs!,
    if (shown != null) 'shown': shown!,
    if (slow != null) 'slow': slow!,
    if (frozen != null) 'frozen': frozen!,
    if (longestMs != null) 'longestMs': longestMs!,
    if (route != null) 'route': route!,
    if (status != null) 'status': status!,
    if (connectMs != null) 'connectMs': connectMs!,
    if (firstSoundMs != null) 'firstSoundMs': firstSoundMs!,
    if (dropouts != null) 'dropouts': dropouts!,
    if (routeChanges != null) 'routeChanges': routeChanges!,
    if (action != null) 'action': action!.toJson(),
    if (target != null) 'target': target!,
    if (book != null) 'book': book!,
    if (text != null) 'text': text!,
  };
}

final class DeviceReportApp {
  const DeviceReportApp({
    required this.platform,
    required this.version,
    this.system,
    this.model,
  });

  factory DeviceReportApp.fromJson(Json json) => DeviceReportApp(
    platform: switch (json['platform']) {
      final v? => v as String,
      _ => throw const FormatException('platform'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    system: switch (json['system']) {
      null => null,
      final v => v as String,
    },
    model: switch (json['model']) {
      null => null,
      final v => v as String,
    },
  );

  final String platform;
  final String version;
  final String? system;
  final String? model;

  Json toJson() => {
    'platform': platform,
    'version': version,
    if (system != null) 'system': system!,
    if (model != null) 'model': model!,
  };
}

enum DeviceReportKind {
  error('error'),
  crash('crash'),
  hang('hang'),
  memoryStop('memory_stop'),
  frames('frames'),
  request('request'),
  start('start'),
  bookOpen('book_open'),
  voice('voice'),
  action('action');

  const DeviceReportKind(this.wire);
  final String wire;

  static DeviceReportKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown DeviceReportKind: $value'),
  );

  String toJson() => wire;
}

final class DeviceReports {
  const DeviceReports({
    required this.batch,
    required this.app,
    required this.entries,
  });

  factory DeviceReports.fromJson(Json json) => DeviceReports(
    batch: switch (json['batch']) {
      final v? => v as String,
      _ => throw const FormatException('batch'),
    },
    app: switch (json['app']) {
      final v? => DeviceReportApp.fromJson(v as Json),
      _ => throw const FormatException('app'),
    },
    entries: switch (json['entries']) {
      final v? => [for (final e in v as List) DeviceReport.fromJson(e as Json)],
      _ => throw const FormatException('entries'),
    },
  );

  final String batch;
  final DeviceReportApp app;
  final List<DeviceReport> entries;

  Json toJson() => {
    'batch': batch,
    'app': app.toJson(),
    'entries': [for (final e in entries) e.toJson()],
  };
}

final class DeviceReportsTaken {
  const DeviceReportsTaken({required this.recorded, required this.development});

  factory DeviceReportsTaken.fromJson(Json json) => DeviceReportsTaken(
    recorded: switch (json['recorded']) {
      final v? => v as bool,
      _ => throw const FormatException('recorded'),
    },
    development: switch (json['development']) {
      final v? => v as bool,
      _ => throw const FormatException('development'),
    },
  );

  final bool recorded;
  final bool development;

  Json toJson() => {'recorded': recorded, 'development': development};
}

final class DisplayAi {
  const DisplayAi({required this.on, this.byUse});

  factory DisplayAi.fromJson(Json json) => DisplayAi(
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
    byUse: switch (json['byUse']) {
      null => null,
      final v => v as bool,
    },
  );

  final bool on;
  final bool? byUse;

  Json toJson() => {'on': on, if (byUse != null) 'byUse': byUse!};
}

final class DisplayApproval {
  const DisplayApproval({
    required this.code,
    this.askFirst,
    this.ai,
    this.aiByUse,
  });

  factory DisplayApproval.fromJson(Json json) => DisplayApproval(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    askFirst: switch (json['askFirst']) {
      null => null,
      final v => v as bool,
    },
    ai: switch (json['ai']) {
      null => null,
      final v => v as bool,
    },
    aiByUse: switch (json['aiByUse']) {
      null => null,
      final v => v as bool,
    },
  );

  final String code;
  final bool? askFirst;
  final bool? ai;
  final bool? aiByUse;

  Json toJson() => {
    'code': code,
    if (askFirst != null) 'askFirst': askFirst!,
    if (ai != null) 'ai': ai!,
    if (aiByUse != null) 'aiByUse': aiByUse!,
  };
}

final class DisplayAskFirst {
  const DisplayAskFirst({required this.on});

  factory DisplayAskFirst.fromJson(Json json) => DisplayAskFirst(
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
  );

  final bool on;

  Json toJson() => {'on': on};
}

final class DisplayAudiobookPlaceSave {
  const DisplayAudiobookPlaceSave({
    required this.version,
    required this.part,
    required this.atMs,
    this.expectedRevision,
  });

  factory DisplayAudiobookPlaceSave.fromJson(Json json) =>
      DisplayAudiobookPlaceSave(
        version: switch (json['version']) {
          final v? => v as String,
          _ => throw const FormatException('version'),
        },
        part: switch (json['part']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('part'),
        },
        atMs: switch (json['atMs']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('atMs'),
        },
        expectedRevision: switch (json['expectedRevision']) {
          null => null,
          final v => (v as num).toInt(),
        },
      );

  final String version;
  final int part;
  final int atMs;
  final int? expectedRevision;

  Json toJson() => {
    'version': version,
    'part': part,
    'atMs': atMs,
    if (expectedRevision != null) 'expectedRevision': expectedRevision!,
  };
}

final class DisplayAudiobookPlaceSaved {
  const DisplayAudiobookPlaceSaved({required this.saved, this.place});

  factory DisplayAudiobookPlaceSaved.fromJson(Json json) =>
      DisplayAudiobookPlaceSaved(
        saved: switch (json['saved']) {
          final v? => v as bool,
          _ => throw const FormatException('saved'),
        },
        place: switch (json['place']) {
          null => null,
          final v => AudiobookPlace.fromJson(v as Json),
        },
      );

  final bool saved;
  final AudiobookPlace? place;

  Json toJson() => {
    'saved': saved,
    if (place != null) 'place': place!.toJson(),
  };
}

enum DisplayBookOpenLayout {
  pdf('pdf'),
  pdfScan('pdf-scan'),
  comic('comic');

  const DisplayBookOpenLayout(this.wire);
  final String wire;

  static DisplayBookOpenLayout fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown DisplayBookOpenLayout: $value'),
  );

  String toJson() => wire;
}

enum DisplayBookOpenPlaceNotice {
  anotherEdition('another_edition');

  const DisplayBookOpenPlaceNotice(this.wire);
  final String wire;

  static DisplayBookOpenPlaceNotice fromJson(Object? value) =>
      values.firstWhere(
        (v) => v.wire == value,
        orElse: () =>
            throw FormatException('Unknown DisplayBookOpenPlaceNotice: $value'),
      );

  String toJson() => wire;
}

final class DisplayBookOpen {
  const DisplayBookOpen({
    required this.editionId,
    required this.title,
    this.author,
    required this.href,
    required this.offset,
    required this.sections,
    required this.text,
    required this.sha256,
    this.revision,
    this.layout,
    this.placeNotice,
  });

  factory DisplayBookOpen.fromJson(Json json) => DisplayBookOpen(
    editionId: switch (json['editionId']) {
      final v? => v as String,
      _ => throw const FormatException('editionId'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    author: switch (json['author']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    sections: switch (json['sections']) {
      final v? => [
        for (final e in v as List) DisplaySectionInfo.fromJson(e as Json),
      ],
      _ => throw const FormatException('sections'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    sha256: switch (json['sha256']) {
      final v? => v as String,
      _ => throw const FormatException('sha256'),
    },
    revision: switch (json['revision']) {
      null => null,
      final v => (v as num).toInt(),
    },
    layout: switch (json['layout']) {
      null => null,
      final v => DisplayBookOpenLayout.fromJson(v),
    },
    placeNotice: switch (json['placeNotice']) {
      null => null,
      final v => DisplayBookOpenPlaceNotice.fromJson(v),
    },
  );

  final String editionId;
  final String title;
  final String? author;
  final String href;
  final int offset;
  final List<DisplaySectionInfo> sections;
  final String text;
  final String sha256;
  final int? revision;
  final DisplayBookOpenLayout? layout;
  final DisplayBookOpenPlaceNotice? placeNotice;

  Json toJson() => {
    'editionId': editionId,
    'title': title,
    if (author != null) 'author': author!,
    'href': href,
    'offset': offset,
    'sections': [for (final e in sections) e.toJson()],
    'text': text,
    'sha256': sha256,
    if (revision != null) 'revision': revision!,
    if (layout != null) 'layout': layout!.toJson(),
    if (placeNotice != null) 'placeNotice': placeNotice!.toJson(),
  };
}

typedef DisplayCandidate = DisplayDevice;

enum DisplayCinemaNotePlacement {
  review('review'),
  left('left');

  const DisplayCinemaNotePlacement(this.wire);
  final String wire;

  static DisplayCinemaNotePlacement fromJson(Object? value) =>
      values.firstWhere(
        (v) => v.wire == value,
        orElse: () =>
            throw FormatException('Unknown DisplayCinemaNotePlacement: $value'),
      );

  String toJson() => wire;
}

final class DisplayCinemaNote {
  const DisplayCinemaNote({
    required this.id,
    required this.title,
    required this.bookTitle,
    required this.chapter,
    required this.body,
    required this.createdAt,
    this.kind,
    this.quote,
    this.bookId,
    this.href,
    this.review,
    this.revision,
    this.placement,
    this.author,
  });

  factory DisplayCinemaNote.fromJson(Json json) => DisplayCinemaNote(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    bookTitle: switch (json['bookTitle']) {
      final v? => v as String,
      _ => throw const FormatException('bookTitle'),
    },
    chapter: switch (json['chapter']) {
      final v? => v as String,
      _ => throw const FormatException('chapter'),
    },
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    kind: switch (json['kind']) {
      null => null,
      final v => v as String,
    },
    quote: switch (json['quote']) {
      null => null,
      final v => v as String,
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    review: switch (json['review']) {
      null => null,
      final v => CardReview.fromJson(v as Json),
    },
    revision: switch (json['revision']) {
      null => null,
      final v => (v as num).toInt(),
    },
    placement: switch (json['placement']) {
      null => null,
      final v => DisplayCinemaNotePlacement.fromJson(v),
    },
    author: switch (json['author']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String title;
  final String bookTitle;
  final String chapter;
  final String body;
  final int createdAt;
  final String? kind;
  final String? quote;
  final String? bookId;
  final String? href;
  final CardReview? review;
  final int? revision;
  final DisplayCinemaNotePlacement? placement;
  final String? author;

  Json toJson() => {
    'id': id,
    'title': title,
    'bookTitle': bookTitle,
    'chapter': chapter,
    'body': body,
    'createdAt': createdAt,
    if (kind != null) 'kind': kind!,
    if (quote != null) 'quote': quote!,
    if (bookId != null) 'bookId': bookId!,
    if (href != null) 'href': href!,
    if (review != null) 'review': review!.toJson(),
    if (revision != null) 'revision': revision!,
    if (placement != null) 'placement': placement!.toJson(),
    if (author != null) 'author': author!,
  };
}

final class DisplayCode {
  const DisplayCode({
    required this.id,
    required this.code,
    required this.proof,
    required this.expiresAt,
  });

  factory DisplayCode.fromJson(Json json) => DisplayCode(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    proof: switch (json['proof']) {
      final v? => v as String,
      _ => throw const FormatException('proof'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
  );

  final String id;
  final String code;
  final String proof;
  final int expiresAt;

  Json toJson() => {
    'id': id,
    'code': code,
    'proof': proof,
    'expiresAt': expiresAt,
  };
}

final class DisplayCommand {
  const DisplayCommand({
    required this.deviceId,
    required this.epoch,
    required this.revision,
    required this.operationId,
    required this.href,
    required this.offset,
  });

  factory DisplayCommand.fromJson(Json json) => DisplayCommand(
    deviceId: switch (json['deviceId']) {
      final v? => v as String,
      _ => throw const FormatException('deviceId'),
    },
    epoch: switch (json['epoch']) {
      final v? => v as String,
      _ => throw const FormatException('epoch'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
  );

  final String deviceId;
  final String epoch;
  final int revision;
  final String operationId;
  final String href;
  final int offset;

  Json toJson() => {
    'deviceId': deviceId,
    'epoch': epoch,
    'revision': revision,
    'operationId': operationId,
    'href': href,
    'offset': offset,
  };
}

final class DisplayDevice {
  const DisplayDevice({
    required this.id,
    required this.name_,
    required this.expiresAt,
    this.permissions,
    this.ai,
    this.aiByUse,
  });

  factory DisplayDevice.fromJson(Json json) => DisplayDevice(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
    permissions: switch (json['permissions']) {
      null => null,
      final v => ReaderPermissions.fromJson(v as Json),
    },
    ai: switch (json['ai']) {
      null => null,
      final v => v as bool,
    },
    aiByUse: switch (json['aiByUse']) {
      null => null,
      final v => v as bool,
    },
  );

  final String id;
  final String name_;
  final int expiresAt;
  final ReaderPermissions? permissions;
  final bool? ai;
  final bool? aiByUse;

  Json toJson() => {
    'id': id,
    'name': name_,
    'expiresAt': expiresAt,
    if (permissions != null) 'permissions': permissions!.toJson(),
    if (ai != null) 'ai': ai!,
    if (aiByUse != null) 'aiByUse': aiByUse!,
  };
}

extension type const DisplayDevices(List<DisplayDevice> value) {
  factory DisplayDevices.fromJson(Object? json) => DisplayDevices([
    for (final e in json! as List) DisplayDevice.fromJson(e as Json),
  ]);
  Object? toJson() => [for (final e in value) e.toJson()];
}

final class DisplayExchange {
  const DisplayExchange({required this.proof});

  factory DisplayExchange.fromJson(Json json) => DisplayExchange(
    proof: switch (json['proof']) {
      final v? => v as String,
      _ => throw const FormatException('proof'),
    },
  );

  final String proof;

  Json toJson() => {'proof': proof};
}

final class DisplayNowInput {
  const DisplayNowInput({
    required this.mode,
    this.bookId,
    this.editionId,
    this.title,
    this.chapter,
    this.href,
    this.offset,
    this.playing,
  });

  factory DisplayNowInput.fromJson(Json json) => DisplayNowInput(
    mode: switch (json['mode']) {
      final v? => v as String,
      _ => throw const FormatException('mode'),
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    editionId: switch (json['editionId']) {
      null => null,
      final v => v as String,
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    offset: switch (json['offset']) {
      null => null,
      final v => (v as num).toInt(),
    },
    playing: switch (json['playing']) {
      null => null,
      final v => v as bool,
    },
  );

  final String mode;
  final String? bookId;
  final String? editionId;
  final String? title;
  final String? chapter;
  final String? href;
  final int? offset;
  final bool? playing;

  Json toJson() => {
    'mode': mode,
    if (bookId != null) 'bookId': bookId!,
    if (editionId != null) 'editionId': editionId!,
    if (title != null) 'title': title!,
    if (chapter != null) 'chapter': chapter!,
    if (href != null) 'href': href!,
    if (offset != null) 'offset': offset!,
    if (playing != null) 'playing': playing!,
  };
}

final class DisplayNowReply {
  const DisplayNowReply({required this.commands});

  factory DisplayNowReply.fromJson(Json json) => DisplayNowReply(
    commands: switch (json['commands']) {
      final v? => [
        for (final e in v as List) RemoteCommand.fromJson(e as Json),
      ],
      _ => throw const FormatException('commands'),
    },
  );

  final List<RemoteCommand> commands;

  Json toJson() => {
    'commands': [for (final e in commands) e.toJson()],
  };
}

final class DisplayPhone {
  const DisplayPhone({required this.near});

  factory DisplayPhone.fromJson(Json json) => DisplayPhone(
    near: switch (json['near']) {
      final v? => v as bool,
      _ => throw const FormatException('near'),
    },
  );

  final bool near;

  Json toJson() => {'near': near};
}

final class DisplayProgressSave {
  const DisplayProgressSave({
    required this.href,
    required this.offset,
    this.expectedRevision,
  });

  factory DisplayProgressSave.fromJson(Json json) => DisplayProgressSave(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    expectedRevision: switch (json['expectedRevision']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String href;
  final int offset;
  final int? expectedRevision;

  Json toJson() => {
    'href': href,
    'offset': offset,
    if (expectedRevision != null) 'expectedRevision': expectedRevision!,
  };
}

final class DisplayReading {
  const DisplayReading({
    required this.title,
    required this.word,
    required this.revision,
  });

  factory DisplayReading.fromJson(Json json) => DisplayReading(
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    word: switch (json['word']) {
      final v? => v as String,
      _ => throw const FormatException('word'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
  );

  final String title;
  final String word;
  final int revision;

  Json toJson() => {'title': title, 'word': word, 'revision': revision};
}

final class DisplayReadingInput {
  const DisplayReadingInput({
    required this.deviceId,
    required this.href,
    required this.offset,
  });

  factory DisplayReadingInput.fromJson(Json json) => DisplayReadingInput(
    deviceId: switch (json['deviceId']) {
      final v? => v as String,
      _ => throw const FormatException('deviceId'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
  );

  final String deviceId;
  final String href;
  final int offset;

  Json toJson() => {'deviceId': deviceId, 'href': href, 'offset': offset};
}

final class DisplayRequest {
  const DisplayRequest({required this.name_, this.apiMajor});

  factory DisplayRequest.fromJson(Json json) => DisplayRequest(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    apiMajor: switch (json['apiMajor']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String name_;
  final int? apiMajor;

  Json toJson() => {'name': name_, if (apiMajor != null) 'apiMajor': apiMajor!};
}

final class DisplayRevision {
  const DisplayRevision({required this.epoch, required this.revision});

  factory DisplayRevision.fromJson(Json json) => DisplayRevision(
    epoch: switch (json['epoch']) {
      final v? => v as String,
      _ => throw const FormatException('epoch'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
  );

  final String epoch;
  final int revision;

  Json toJson() => {'epoch': epoch, 'revision': revision};
}

final class DisplaySaveReply {
  const DisplaySaveReply({required this.saved, required this.checkpoint});

  factory DisplaySaveReply.fromJson(Json json) => DisplaySaveReply(
    saved: switch (json['saved']) {
      final v? => v as bool,
      _ => throw const FormatException('saved'),
    },
    checkpoint: switch (json['checkpoint']) {
      final v? => Checkpoint.fromJson(v as Json),
      _ => throw const FormatException('checkpoint'),
    },
  );

  final bool saved;
  final Checkpoint checkpoint;

  Json toJson() => {'saved': saved, 'checkpoint': checkpoint.toJson()};
}

final class DisplaySectionContent {
  const DisplaySectionContent({
    required this.href,
    required this.text,
    required this.sha256,
  });

  factory DisplaySectionContent.fromJson(Json json) => DisplaySectionContent(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    sha256: switch (json['sha256']) {
      final v? => v as String,
      _ => throw const FormatException('sha256'),
    },
  );

  final String href;
  final String text;
  final String sha256;

  Json toJson() => {'href': href, 'text': text, 'sha256': sha256};
}

final class DisplaySectionInfo {
  const DisplaySectionInfo({
    required this.href,
    required this.index_,
    required this.length,
    this.chapter,
    this.minutes,
    this.notes,
    this.words,
    this.completed,
    this.title,
    this.depth,
  });

  factory DisplaySectionInfo.fromJson(Json json) => DisplaySectionInfo(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    index_: switch (json['index']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('index'),
    },
    length: switch (json['length']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('length'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    minutes: switch (json['minutes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    notes: switch (json['notes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    words: switch (json['words']) {
      null => null,
      final v => (v as num).toInt(),
    },
    completed: switch (json['completed']) {
      null => null,
      final v => v as bool,
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    depth: switch (json['depth']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String href;
  final int index_;
  final int length;
  final int? chapter;
  final int? minutes;
  final int? notes;
  final int? words;
  final bool? completed;
  final String? title;
  final int? depth;

  Json toJson() => {
    'href': href,
    'index': index_,
    'length': length,
    if (chapter != null) 'chapter': chapter!,
    if (minutes != null) 'minutes': minutes!,
    if (notes != null) 'notes': notes!,
    if (words != null) 'words': words!,
    if (completed != null) 'completed': completed!,
    if (title != null) 'title': title!,
    if (depth != null) 'depth': depth!,
  };
}

final class DisplayStateInput {
  const DisplayStateInput({
    required this.mode,
    this.bookId,
    this.editionId,
    this.title,
    this.chapter,
    this.section,
    this.href,
    this.offset,
    this.percent,
    this.playing,
    this.speed,
    this.slowest,
    this.fastest,
    this.saved,
    this.bookmarked,
    this.can,
    this.field,
    this.showing,
    this.handoff,
    this.film,
  });

  factory DisplayStateInput.fromJson(Json json) => DisplayStateInput(
    mode: switch (json['mode']) {
      final v? => v as String,
      _ => throw const FormatException('mode'),
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    editionId: switch (json['editionId']) {
      null => null,
      final v => v as String,
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => v as String,
    },
    section: switch (json['section']) {
      null => null,
      final v => (v as num).toInt(),
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    offset: switch (json['offset']) {
      null => null,
      final v => (v as num).toInt(),
    },
    percent: switch (json['percent']) {
      null => null,
      final v => (v as num).toInt(),
    },
    playing: switch (json['playing']) {
      null => null,
      final v => v as bool,
    },
    speed: switch (json['speed']) {
      null => null,
      final v => (v as num).toInt(),
    },
    slowest: switch (json['slowest']) {
      null => null,
      final v => (v as num).toInt(),
    },
    fastest: switch (json['fastest']) {
      null => null,
      final v => (v as num).toInt(),
    },
    saved: switch (json['saved']) {
      null => null,
      final v => v as bool,
    },
    bookmarked: switch (json['bookmarked']) {
      null => null,
      final v => v as bool,
    },
    can: switch (json['can']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    field: switch (json['field']) {
      null => null,
      final v => RemoteField.fromJson(v as Json),
    },
    showing: switch (json['showing']) {
      null => null,
      final v => v as String,
    },
    handoff: switch (json['handoff']) {
      null => null,
      final v => RemoteHandoff.fromJson(v as Json),
    },
    film: switch (json['film']) {
      null => null,
      final v => RemoteFilm.fromJson(v as Json),
    },
  );

  final String mode;
  final String? bookId;
  final String? editionId;
  final String? title;
  final String? chapter;
  final int? section;
  final String? href;
  final int? offset;
  final int? percent;
  final bool? playing;
  final int? speed;
  final int? slowest;
  final int? fastest;
  final bool? saved;
  final bool? bookmarked;
  final List<String>? can;
  final RemoteField? field;
  final String? showing;
  final RemoteHandoff? handoff;
  final RemoteFilm? film;

  Json toJson() => {
    'mode': mode,
    if (bookId != null) 'bookId': bookId!,
    if (editionId != null) 'editionId': editionId!,
    if (title != null) 'title': title!,
    if (chapter != null) 'chapter': chapter!,
    if (section != null) 'section': section!,
    if (href != null) 'href': href!,
    if (offset != null) 'offset': offset!,
    if (percent != null) 'percent': percent!,
    if (playing != null) 'playing': playing!,
    if (speed != null) 'speed': speed!,
    if (slowest != null) 'slowest': slowest!,
    if (fastest != null) 'fastest': fastest!,
    if (saved != null) 'saved': saved!,
    if (bookmarked != null) 'bookmarked': bookmarked!,
    if (can != null) 'can': can!,
    if (field != null) 'field': field!.toJson(),
    if (showing != null) 'showing': showing!,
    if (handoff != null) 'handoff': handoff!.toJson(),
    if (film != null) 'film': film!.toJson(),
  };
}

final class DisplayTurn {
  const DisplayTurn({
    required this.id,
    required this.name_,
    required this.reader,
    required this.readerId,
    required this.askFirst,
    required this.open,
    required this.refused,
  });

  factory DisplayTurn.fromJson(Json json) => DisplayTurn(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    reader: switch (json['reader']) {
      final v? => v as String,
      _ => throw const FormatException('reader'),
    },
    readerId: switch (json['readerId']) {
      final v? => v as String,
      _ => throw const FormatException('readerId'),
    },
    askFirst: switch (json['askFirst']) {
      final v? => v as bool,
      _ => throw const FormatException('askFirst'),
    },
    open: switch (json['open']) {
      final v? => v as bool,
      _ => throw const FormatException('open'),
    },
    refused: switch (json['refused']) {
      final v? => v as bool,
      _ => throw const FormatException('refused'),
    },
  );

  final String id;
  final String name_;
  final String reader;
  final String readerId;
  final bool askFirst;
  final bool open;
  final bool refused;

  Json toJson() => {
    'id': id,
    'name': name_,
    'reader': reader,
    'readerId': readerId,
    'askFirst': askFirst,
    'open': open,
    'refused': refused,
  };
}

final class DisplayTurnAnswer {
  const DisplayTurnAnswer({required this.yes});

  factory DisplayTurnAnswer.fromJson(Json json) => DisplayTurnAnswer(
    yes: switch (json['yes']) {
      final v? => v as bool,
      _ => throw const FormatException('yes'),
    },
  );

  final bool yes;

  Json toJson() => {'yes': yes};
}

final class DisplayWaiting {
  const DisplayWaiting({
    required this.commands,
    required this.server,
    this.takes,
    this.changed,
    this.ai,
    this.aiByUse,
  });

  factory DisplayWaiting.fromJson(Json json) => DisplayWaiting(
    commands: switch (json['commands']) {
      final v? => [
        for (final e in v as List) RemoteCommand.fromJson(e as Json),
      ],
      _ => throw const FormatException('commands'),
    },
    server: switch (json['server']) {
      final v? => v as String,
      _ => throw const FormatException('server'),
    },
    takes: switch (json['takes']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    changed: switch (json['changed']) {
      null => null,
      final v => v as String,
    },
    ai: switch (json['ai']) {
      null => null,
      final v => v as bool,
    },
    aiByUse: switch (json['aiByUse']) {
      null => null,
      final v => v as bool,
    },
  );

  final List<RemoteCommand> commands;
  final String server;
  final List<String>? takes;
  final String? changed;
  final bool? ai;
  final bool? aiByUse;

  Json toJson() => {
    'commands': [for (final e in commands) e.toJson()],
    'server': server,
    if (takes != null) 'takes': takes!,
    if (changed != null) 'changed': changed!,
    if (ai != null) 'ai': ai!,
    if (aiByUse != null) 'aiByUse': aiByUse!,
  };
}

final class EgressRefusalView {
  const EgressRefusalView({
    required this.at,
    required this.method,
    required this.host,
    required this.port,
    required this.reason,
  });

  factory EgressRefusalView.fromJson(Json json) => EgressRefusalView(
    at: switch (json['at']) {
      null => null,
      final v => v as String,
    },
    method: switch (json['method']) {
      null => null,
      final v => v as String,
    },
    host: switch (json['host']) {
      null => null,
      final v => v as String,
    },
    port: switch (json['port']) {
      null => null,
      final v => v as String,
    },
    reason: switch (json['reason']) {
      null => null,
      final v => v as String,
    },
  );

  final String? at;
  final String? method;
  final String? host;
  final String? port;
  final String? reason;

  Json toJson() => {
    'at': at == null ? null : at!,
    'method': method == null ? null : method!,
    'host': host == null ? null : host!,
    'port': port == null ? null : port!,
    'reason': reason == null ? null : reason!,
  };
}

enum EgressViewState {
  stopped('stopped'),
  running('running'),
  restarting('restarting'),
  failed('failed');

  const EgressViewState(this.wire);
  final String wire;

  static EgressViewState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown EgressViewState: $value'),
  );

  String toJson() => wire;
}

final class EgressView {
  const EgressView({
    required this.provider,
    required this.label,
    required this.state,
    required this.hosts,
    required this.openWeb,
    required this.since,
    required this.restarts,
    required this.problem,
    required this.admitted,
    required this.refused,
    required this.refusals,
  });

  factory EgressView.fromJson(Json json) => EgressView(
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    state: switch (json['state']) {
      final v? => EgressViewState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    hosts: switch (json['hosts']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('hosts'),
    },
    openWeb: switch (json['openWeb']) {
      final v? => v as bool,
      _ => throw const FormatException('openWeb'),
    },
    since: switch (json['since']) {
      null => null,
      final v => (v as num).toInt(),
    },
    restarts: switch (json['restarts']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('restarts'),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => v as String,
    },
    admitted: switch (json['admitted']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('admitted'),
    },
    refused: switch (json['refused']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('refused'),
    },
    refusals: switch (json['refusals']) {
      final v? => [
        for (final e in v as List) EgressRefusalView.fromJson(e as Json),
      ],
      _ => throw const FormatException('refusals'),
    },
  );

  final String provider;
  final String label;
  final EgressViewState state;
  final List<String> hosts;
  final bool openWeb;
  final int? since;
  final int restarts;
  final String? problem;
  final int admitted;
  final int refused;
  final List<EgressRefusalView> refusals;

  Json toJson() => {
    'provider': provider,
    'label': label,
    'state': state.toJson(),
    'hosts': hosts,
    'openWeb': openWeb,
    'since': since == null ? null : since!,
    'restarts': restarts,
    'problem': problem == null ? null : problem!,
    'admitted': admitted,
    'refused': refused,
    'refusals': [for (final e in refusals) e.toJson()],
  };
}

final class EnrichmentEditRequest {
  const EnrichmentEditRequest({
    this.audience,
    required this.expectedRevision,
    required this.operationId,
    this.valueText,
    this.protected,
    this.acceptCandidateRevision,
  });

  factory EnrichmentEditRequest.fromJson(Json json) => EnrichmentEditRequest(
    audience: switch (json['audience']) {
      null => null,
      final v => v as Object,
    },
    expectedRevision: switch (json['expectedRevision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expectedRevision'),
    },
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    valueText: switch (json['valueText']) {
      null => null,
      final v => v as String,
    },
    protected: switch (json['protected']) {
      null => null,
      final v => v as bool,
    },
    acceptCandidateRevision: switch (json['acceptCandidateRevision']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final Object? audience;
  final int expectedRevision;
  final String operationId;
  final String? valueText;
  final bool? protected;
  final int? acceptCandidateRevision;

  Json toJson() => {
    if (audience != null) 'audience': audience!,
    'expectedRevision': expectedRevision,
    'operationId': operationId,
    if (valueText != null) 'valueText': valueText!,
    if (protected != null) 'protected': protected!,
    if (acceptCandidateRevision != null)
      'acceptCandidateRevision': acceptCandidateRevision!,
  };
}

final class EnrichmentField {
  const EnrichmentField({
    required this.fieldKey,
    required this.audience,
    required this.revision,
    required this.origin,
    required this.valueText,
    required this.quote,
    required this.quoteHref,
    required this.quoteStart,
    required this.quoteEnd,
    required this.maxInputSpineIndex,
    required this.maxInputHref,
    required this.maxInputEndUtf16,
    required this.language,
    required this.recipe,
    required this.providerProfile,
    required this.protected,
    required this.reviewState,
    this.pendingCandidateRevision,
    required this.createdAt,
  });

  factory EnrichmentField.fromJson(Json json) => EnrichmentField(
    fieldKey: switch (json['fieldKey']) {
      final v? => v as String,
      _ => throw const FormatException('fieldKey'),
    },
    audience: switch (json['audience']) {
      final v? => v as Object,
      _ => throw const FormatException('audience'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    origin: switch (json['origin']) {
      final v? => v as Object,
      _ => throw const FormatException('origin'),
    },
    valueText: switch (json['valueText']) {
      final v? => v as String,
      _ => throw const FormatException('valueText'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    quoteHref: switch (json['quoteHref']) {
      final v? => v as String,
      _ => throw const FormatException('quoteHref'),
    },
    quoteStart: switch (json['quoteStart']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('quoteStart'),
    },
    quoteEnd: switch (json['quoteEnd']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('quoteEnd'),
    },
    maxInputSpineIndex: switch (json['maxInputSpineIndex']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('maxInputSpineIndex'),
    },
    maxInputHref: switch (json['maxInputHref']) {
      final v? => v as String,
      _ => throw const FormatException('maxInputHref'),
    },
    maxInputEndUtf16: switch (json['maxInputEndUtf16']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('maxInputEndUtf16'),
    },
    language: switch (json['language']) {
      final v? => v as String,
      _ => throw const FormatException('language'),
    },
    recipe: switch (json['recipe']) {
      final v? => v as String,
      _ => throw const FormatException('recipe'),
    },
    providerProfile: switch (json['providerProfile']) {
      final v? => v as String,
      _ => throw const FormatException('providerProfile'),
    },
    protected: switch (json['protected']) {
      final v? => v as bool,
      _ => throw const FormatException('protected'),
    },
    reviewState: switch (json['reviewState']) {
      final v? => v as Object,
      _ => throw const FormatException('reviewState'),
    },
    pendingCandidateRevision: switch (json['pendingCandidateRevision']) {
      null => null,
      final v => (v as num).toInt(),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
  );

  final String fieldKey;
  final Object audience;
  final int revision;
  final Object origin;
  final String valueText;
  final String quote;
  final String quoteHref;
  final int quoteStart;
  final int quoteEnd;
  final int maxInputSpineIndex;
  final String maxInputHref;
  final int maxInputEndUtf16;
  final String language;
  final String recipe;
  final String providerProfile;
  final bool protected;
  final Object reviewState;
  final int? pendingCandidateRevision;
  final int createdAt;

  Json toJson() => {
    'fieldKey': fieldKey,
    'audience': audience,
    'revision': revision,
    'origin': origin,
    'valueText': valueText,
    'quote': quote,
    'quoteHref': quoteHref,
    'quoteStart': quoteStart,
    'quoteEnd': quoteEnd,
    'maxInputSpineIndex': maxInputSpineIndex,
    'maxInputHref': maxInputHref,
    'maxInputEndUtf16': maxInputEndUtf16,
    'language': language,
    'recipe': recipe,
    'providerProfile': providerProfile,
    'protected': protected,
    'reviewState': reviewState,
    if (pendingCandidateRevision != null)
      'pendingCandidateRevision': pendingCandidateRevision!,
    'createdAt': createdAt,
  };
}

final class EnrichmentProjection {
  const EnrichmentProjection({required this.editionId, required this.fields});

  factory EnrichmentProjection.fromJson(Json json) => EnrichmentProjection(
    editionId: switch (json['editionId']) {
      final v? => v as String,
      _ => throw const FormatException('editionId'),
    },
    fields: switch (json['fields']) {
      final v? => [
        for (final e in v as List) EnrichmentField.fromJson(e as Json),
      ],
      _ => throw const FormatException('fields'),
    },
  );

  final String editionId;
  final List<EnrichmentField> fields;

  Json toJson() => {
    'editionId': editionId,
    'fields': [for (final e in fields) e.toJson()],
  };
}

final class ApiError {
  const ApiError({required this.code});

  factory ApiError.fromJson(Json json) => ApiError(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
  );

  final String code;

  Json toJson() => {'code': code};
}

final class ExportLink {
  const ExportLink({required this.path});

  factory ExportLink.fromJson(Json json) => ExportLink(
    path: switch (json['path']) {
      final v? => v as String,
      _ => throw const FormatException('path'),
    },
  );

  final String path;

  Json toJson() => {'path': path};
}

enum ExportOptionsFormat {
  zip('zip'),
  markdown('markdown'),
  json('json');

  const ExportOptionsFormat(this.wire);
  final String wire;

  static ExportOptionsFormat fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ExportOptionsFormat: $value'),
  );

  String toJson() => wire;
}

final class ExportOptions {
  const ExportOptions({
    this.format,
    this.notes = true,
    this.reading = true,
    this.ask = true,
    this.folder = 'WordPerch',
    this.book,
  });

  factory ExportOptions.fromJson(Json json) => ExportOptions(
    format: switch (json['format']) {
      null => null,
      final v => ExportOptionsFormat.fromJson(v),
    },
    notes: switch (json['notes']) {
      null => true,
      final v => v as bool,
    },
    reading: switch (json['reading']) {
      null => true,
      final v => v as bool,
    },
    ask: switch (json['ask']) {
      null => true,
      final v => v as bool,
    },
    folder: switch (json['folder']) {
      null => 'WordPerch',
      final v => v as String,
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
  );

  final ExportOptionsFormat? format;
  final bool notes;
  final bool reading;
  final bool ask;
  final String folder;
  final String? book;

  Json toJson() => {
    if (format != null) 'format': format!.toJson(),
    'notes': notes,
    'reading': reading,
    'ask': ask,
    'folder': folder,
    if (book != null) 'book': book!,
  };
}

final class Features {
  const Features({
    required this.apiMajor,
    required this.libraryConfigured,
    required this.displayMajor,
  });

  factory Features.fromJson(Json json) => Features(
    apiMajor: switch (json['apiMajor']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('apiMajor'),
    },
    libraryConfigured: switch (json['libraryConfigured']) {
      final v? => v as bool,
      _ => throw const FormatException('libraryConfigured'),
    },
    displayMajor: switch (json['displayMajor']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('displayMajor'),
    },
  );

  final int apiMajor;
  final bool libraryConfigured;
  final int displayMajor;

  Json toJson() => {
    'apiMajor': apiMajor,
    'libraryConfigured': libraryConfigured,
    'displayMajor': displayMajor,
  };
}

enum FeedbackChangeState {
  new_('new'),
  read('read'),
  done('done');

  const FeedbackChangeState(this.wire);
  final String wire;

  static FeedbackChangeState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown FeedbackChangeState: $value'),
  );

  String toJson() => wire;
}

final class FeedbackChange {
  const FeedbackChange({required this.state});

  factory FeedbackChange.fromJson(Json json) => FeedbackChange(
    state: switch (json['state']) {
      final v? => FeedbackChangeState.fromJson(v),
      _ => throw const FormatException('state'),
    },
  );

  final FeedbackChangeState state;

  Json toJson() => {'state': state.toJson()};
}

enum FeedbackInputKind {
  idea('idea'),
  problem('problem'),
  book('book');

  const FeedbackInputKind(this.wire);
  final String wire;

  static FeedbackInputKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown FeedbackInputKind: $value'),
  );

  String toJson() => wire;
}

final class FeedbackInput {
  const FeedbackInput({
    required this.kind,
    required this.body,
    this.bookId,
    this.diagnostics,
  });

  factory FeedbackInput.fromJson(Json json) => FeedbackInput(
    kind: switch (json['kind']) {
      final v? => FeedbackInputKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    diagnostics: switch (json['diagnostics']) {
      null => null,
      final v => v as String,
    },
  );

  final FeedbackInputKind kind;
  final String body;
  final String? bookId;
  final String? diagnostics;

  Json toJson() => {
    'kind': kind.toJson(),
    'body': body,
    if (bookId != null) 'bookId': bookId!,
    if (diagnostics != null) 'diagnostics': diagnostics!,
  };
}

enum FeedbackItemKind {
  idea('idea'),
  problem('problem'),
  book('book');

  const FeedbackItemKind(this.wire);
  final String wire;

  static FeedbackItemKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown FeedbackItemKind: $value'),
  );

  String toJson() => wire;
}

enum FeedbackItemState {
  new_('new'),
  read('read'),
  done('done');

  const FeedbackItemState(this.wire);
  final String wire;

  static FeedbackItemState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown FeedbackItemState: $value'),
  );

  String toJson() => wire;
}

final class FeedbackItem {
  const FeedbackItem({
    required this.id,
    required this.reader,
    required this.kind,
    this.bookId,
    this.bookTitle,
    required this.body,
    this.diagnostics,
    required this.state,
    required this.createdAt,
    this.reply,
    this.replyUpTo,
  });

  factory FeedbackItem.fromJson(Json json) => FeedbackItem(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    reader: switch (json['reader']) {
      final v? => v as String,
      _ => throw const FormatException('reader'),
    },
    kind: switch (json['kind']) {
      final v? => FeedbackItemKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    bookTitle: switch (json['bookTitle']) {
      null => null,
      final v => v as String,
    },
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    diagnostics: switch (json['diagnostics']) {
      null => null,
      final v => v as String,
    },
    state: switch (json['state']) {
      final v? => FeedbackItemState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    reply: switch (json['reply']) {
      null => null,
      final v => v as String,
    },
    replyUpTo: switch (json['replyUpTo']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String id;
  final String reader;
  final FeedbackItemKind kind;
  final String? bookId;
  final String? bookTitle;
  final String body;
  final String? diagnostics;
  final FeedbackItemState state;
  final int createdAt;
  final String? reply;
  final int? replyUpTo;

  Json toJson() => {
    'id': id,
    'reader': reader,
    'kind': kind.toJson(),
    if (bookId != null) 'bookId': bookId!,
    if (bookTitle != null) 'bookTitle': bookTitle!,
    'body': body,
    if (diagnostics != null) 'diagnostics': diagnostics!,
    'state': state.toJson(),
    'createdAt': createdAt,
    if (reply != null) 'reply': reply!,
    if (replyUpTo != null) 'replyUpTo': replyUpTo!,
  };
}

final class FeedbackList {
  const FeedbackList({required this.items});

  factory FeedbackList.fromJson(Json json) => FeedbackList(
    items: switch (json['items']) {
      final v? => [for (final e in v as List) FeedbackItem.fromJson(e as Json)],
      _ => throw const FormatException('items'),
    },
  );

  final List<FeedbackItem> items;

  Json toJson() => {
    'items': [for (final e in items) e.toJson()],
  };
}

final class FeedbackReply {
  const FeedbackReply({required this.body, this.upToChapter});

  factory FeedbackReply.fromJson(Json json) => FeedbackReply(
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    upToChapter: switch (json['upToChapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String body;
  final int? upToChapter;

  Json toJson() => {
    'body': body,
    if (upToChapter != null) 'upToChapter': upToChapter!,
  };
}

final class FinishChange {
  const FinishChange({required this.bookId, this.at, this.to});

  factory FinishChange.fromJson(Json json) => FinishChange(
    bookId: switch (json['bookId']) {
      final v? => v as String,
      _ => throw const FormatException('bookId'),
    },
    at: switch (json['at']) {
      null => null,
      final v => (v as num).toInt(),
    },
    to: switch (json['to']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String bookId;
  final int? at;
  final int? to;

  Json toJson() => {
    'bookId': bookId,
    if (at != null) 'at': at!,
    if (to != null) 'to': to!,
  };
}

final class FinishDates {
  const FinishDates({required this.finishes});

  factory FinishDates.fromJson(Json json) => FinishDates(
    finishes: switch (json['finishes']) {
      final v? => [for (final e in v as List) (e as num).toInt()],
      _ => throw const FormatException('finishes'),
    },
  );

  final List<int> finishes;

  Json toJson() => {'finishes': finishes};
}

final class FolderDone {
  const FolderDone({required this.ok});

  factory FolderDone.fromJson(Json json) => FolderDone(
    ok: switch (json['ok']) {
      final v? => v as bool,
      _ => throw const FormatException('ok'),
    },
  );

  final bool ok;

  Json toJson() => {'ok': ok};
}

final class FolderEdit {
  const FolderEdit({
    required this.title,
    required this.authors,
    required this.series,
  });

  factory FolderEdit.fromJson(Json json) => FolderEdit(
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    authors: switch (json['authors']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('authors'),
    },
    series: switch (json['series']) {
      null => null,
      final v => v as String,
    },
  );

  final String title;
  final List<String> authors;
  final String? series;

  Json toJson() => {
    'title': title,
    'authors': authors,
    'series': series == null ? null : series!,
  };
}

final class FolderEntry {
  const FolderEntry({
    required this.id,
    required this.path,
    required this.digest,
    required this.metadata,
    required this.addedAt,
    required this.changedAt,
  });

  factory FolderEntry.fromJson(Json json) => FolderEntry(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    path: switch (json['path']) {
      final v? => v as String,
      _ => throw const FormatException('path'),
    },
    digest: switch (json['digest']) {
      final v? => v as String,
      _ => throw const FormatException('digest'),
    },
    metadata: switch (json['metadata']) {
      final v? => FolderMetadata.fromJson(v as Json),
      _ => throw const FormatException('metadata'),
    },
    addedAt: switch (json['addedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('addedAt'),
    },
    changedAt: switch (json['changedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('changedAt'),
    },
  );

  final String id;
  final String path;
  final String digest;
  final FolderMetadata metadata;
  final int addedAt;
  final int changedAt;

  Json toJson() => {
    'id': id,
    'path': path,
    'digest': digest,
    'metadata': metadata.toJson(),
    'addedAt': addedAt,
    'changedAt': changedAt,
  };
}

final class FolderFile {
  const FolderFile({required this.name_, required this.stamp});

  factory FolderFile.fromJson(Json json) => FolderFile(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    stamp: switch (json['stamp']) {
      final v? => v as String,
      _ => throw const FormatException('stamp'),
    },
  );

  final String name_;
  final String stamp;

  Json toJson() => {'name': name_, 'stamp': stamp};
}

final class FolderIdentifier {
  const FolderIdentifier({required this.kind, required this.value});

  factory FolderIdentifier.fromJson(Json json) => FolderIdentifier(
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    value: switch (json['value']) {
      final v? => v as String,
      _ => throw const FormatException('value'),
    },
  );

  final String kind;
  final String value;

  Json toJson() => {'kind': kind, 'value': value};
}

final class FolderMetadata {
  const FolderMetadata({
    required this.title,
    required this.authors,
    required this.series,
    required this.language,
    required this.publisher,
    required this.isbn,
    required this.cover,
    required this.words,
    this.number,
    this.description,
    this.date,
    this.identifiers,
  });

  factory FolderMetadata.fromJson(Json json) => FolderMetadata(
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    authors: switch (json['authors']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('authors'),
    },
    series: switch (json['series']) {
      null => null,
      final v => v as String,
    },
    language: switch (json['language']) {
      null => null,
      final v => v as String,
    },
    publisher: switch (json['publisher']) {
      null => null,
      final v => v as String,
    },
    isbn: switch (json['isbn']) {
      null => null,
      final v => v as String,
    },
    cover: switch (json['cover']) {
      null => null,
      final v => v as String,
    },
    words: switch (json['words']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('words'),
    },
    number: switch (json['number']) {
      null => null,
      final v => _number(v),
    },
    description: switch (json['description']) {
      null => null,
      final v => v as String,
    },
    date: switch (json['date']) {
      null => null,
      final v => v as String,
    },
    identifiers: switch (json['identifiers']) {
      null => null,
      final v => [
        for (final e in v as List) FolderIdentifier.fromJson(e as Json),
      ],
    },
  );

  final String title;
  final List<String> authors;
  final String? series;
  final String? language;
  final String? publisher;
  final String? isbn;
  final String? cover;
  final int words;
  final double? number;
  final String? description;
  final String? date;
  final List<FolderIdentifier>? identifiers;

  Json toJson() => {
    'title': title,
    'authors': authors,
    'series': series == null ? null : series!,
    'language': language == null ? null : language!,
    'publisher': publisher == null ? null : publisher!,
    'isbn': isbn == null ? null : isbn!,
    'cover': cover == null ? null : cover!,
    'words': words,
    if (number != null) 'number': number!,
    if (description != null) 'description': description!,
    if (date != null) 'date': date!,
    if (identifiers != null)
      'identifiers': [for (final e in identifiers!) e.toJson()],
  };
}

final class FolderPatch {
  const FolderPatch({required this.correction});

  factory FolderPatch.fromJson(Json json) => FolderPatch(
    correction: switch (json['correction']) {
      null => null,
      final v => FolderEdit.fromJson(v as Json),
    },
  );

  final FolderEdit? correction;

  Json toJson() => {
    'correction': correction == null ? null : correction!.toJson(),
  };
}

final class FolderScan {
  const FolderScan({
    required this.found,
    required this.indexed,
    required this.unchanged,
    required this.removed,
    required this.remaining,
    required this.refused,
  });

  factory FolderScan.fromJson(Json json) => FolderScan(
    found: switch (json['found']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('found'),
    },
    indexed: switch (json['indexed']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('indexed'),
    },
    unchanged: switch (json['unchanged']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('unchanged'),
    },
    removed: switch (json['removed']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('removed'),
    },
    remaining: switch (json['remaining']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('remaining'),
    },
    refused: switch (json['refused']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('refused'),
    },
  );

  final int found;
  final int indexed;
  final int unchanged;
  final int removed;
  final int remaining;
  final int refused;

  Json toJson() => {
    'found': found,
    'indexed': indexed,
    'unchanged': unchanged,
    'removed': removed,
    'remaining': remaining,
    'refused': refused,
  };
}

final class FolderSource {
  const FolderSource({
    required this.directory,
    required this.writable,
    required this.connection,
    required this.failure,
    required this.scannedAt,
  });

  factory FolderSource.fromJson(Json json) => FolderSource(
    directory: switch (json['directory']) {
      final v? => v as String,
      _ => throw const FormatException('directory'),
    },
    writable: switch (json['writable']) {
      final v? => v as bool,
      _ => throw const FormatException('writable'),
    },
    connection: switch (json['connection']) {
      null => null,
      final v => v as String,
    },
    failure: switch (json['failure']) {
      null => null,
      final v => v as String,
    },
    scannedAt: switch (json['scannedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String directory;
  final bool writable;
  final String? connection;
  final String? failure;
  final int? scannedAt;

  Json toJson() => {
    'directory': directory,
    'writable': writable,
    'connection': connection == null ? null : connection!,
    'failure': failure == null ? null : failure!,
    'scannedAt': scannedAt == null ? null : scannedAt!,
  };
}

final class FolderUpload {
  const FolderUpload({
    required this.name_,
    required this.stamp,
    required this.bytes,
  });

  factory FolderUpload.fromJson(Json json) => FolderUpload(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    stamp: switch (json['stamp']) {
      final v? => v as String,
      _ => throw const FormatException('stamp'),
    },
    bytes: switch (json['bytes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('bytes'),
    },
  );

  final String name_;
  final String stamp;
  final int bytes;

  Json toJson() => {'name': name_, 'stamp': stamp, 'bytes': bytes};
}

final class FontRename {
  const FontRename({required this.family});

  factory FontRename.fromJson(Json json) => FontRename(
    family: switch (json['family']) {
      final v? => v as String,
      _ => throw const FormatException('family'),
    },
  );

  final String family;

  Json toJson() => {'family': family};
}

final class Genre {
  const Genre({required this.name_, required this.books, this.covers});

  factory Genre.fromJson(Json json) => Genre(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    books: switch (json['books']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('books'),
    },
    covers: switch (json['covers']) {
      null => null,
      final v => [for (final e in v as List) CoverBook.fromJson(e as Json)],
    },
  );

  final String name_;
  final int books;
  final List<CoverBook>? covers;

  Json toJson() => {
    'name': name_,
    'books': books,
    if (covers != null) 'covers': [for (final e in covers!) e.toJson()],
  };
}

final class Genres {
  const Genres({required this.genres});

  factory Genres.fromJson(Json json) => Genres(
    genres: switch (json['genres']) {
      final v? => [for (final e in v as List) Genre.fromJson(e as Json)],
      _ => throw const FormatException('genres'),
    },
  );

  final List<Genre> genres;

  Json toJson() => {
    'genres': [for (final e in genres) e.toJson()],
  };
}

final class GoalsChange {
  const GoalsChange({this.booksPerYear, this.minutesPerDay, this.revision});

  factory GoalsChange.fromJson(Json json) => GoalsChange(
    booksPerYear: switch (json['booksPerYear']) {
      null => null,
      final v => (v as num).toInt(),
    },
    minutesPerDay: switch (json['minutesPerDay']) {
      null => null,
      final v => (v as num).toInt(),
    },
    revision: switch (json['revision']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int? booksPerYear;
  final int? minutesPerDay;
  final int? revision;

  Json toJson() => {
    if (booksPerYear != null) 'booksPerYear': booksPerYear!,
    if (minutesPerDay != null) 'minutesPerDay': minutesPerDay!,
    if (revision != null) 'revision': revision!,
  };
}

final class GroupPermission {
  const GroupPermission({
    required this.group,
    this.libraries,
    this.download,
    this.upload,
    this.metadata,
    this.intelligence,
  });

  factory GroupPermission.fromJson(Json json) => GroupPermission(
    group: switch (json['group']) {
      final v? => v as String,
      _ => throw const FormatException('group'),
    },
    libraries: switch (json['libraries']) {
      null => null,
      final v => [for (final e in v as List) ProviderId.fromJson(e)],
    },
    download: switch (json['download']) {
      null => null,
      final v => v as bool,
    },
    upload: switch (json['upload']) {
      null => null,
      final v => v as bool,
    },
    metadata: switch (json['metadata']) {
      null => null,
      final v => v as bool,
    },
    intelligence: switch (json['intelligence']) {
      null => null,
      final v => v as bool,
    },
  );

  final String group;
  final List<ProviderId>? libraries;
  final bool? download;
  final bool? upload;
  final bool? metadata;
  final bool? intelligence;

  Json toJson() => {
    'group': group,
    if (libraries != null)
      'libraries': [for (final e in libraries!) e.toJson()],
    if (download != null) 'download': download!,
    if (upload != null) 'upload': upload!,
    if (metadata != null) 'metadata': metadata!,
    if (intelligence != null) 'intelligence': intelligence!,
  };
}

enum HarnessCheckOutcome {
  updated('updated'),
  unchanged('unchanged'),
  failed('failed'),
  waitingForIdle('waiting_for_idle');

  const HarnessCheckOutcome(this.wire);
  final String wire;

  static HarnessCheckOutcome fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown HarnessCheckOutcome: $value'),
  );

  String toJson() => wire;
}

final class HarnessCheck {
  const HarnessCheck({required this.at, required this.outcome, this.reasons});

  factory HarnessCheck.fromJson(Json json) => HarnessCheck(
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    outcome: switch (json['outcome']) {
      final v? => HarnessCheckOutcome.fromJson(v),
      _ => throw const FormatException('outcome'),
    },
    reasons: switch (json['reasons']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final int at;
  final HarnessCheckOutcome outcome;
  final List<String>? reasons;

  Json toJson() => {
    'at': at,
    'outcome': outcome.toJson(),
    if (reasons != null) 'reasons': reasons!,
  };
}

enum HarnessInstallPhase {
  waiting('waiting'),
  downloading('downloading'),
  building('building'),
  checking('checking');

  const HarnessInstallPhase(this.wire);
  final String wire;

  static HarnessInstallPhase fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown HarnessInstallPhase: $value'),
  );

  String toJson() => wire;
}

final class HarnessInstall {
  const HarnessInstall({required this.phase, this.received, this.total});

  factory HarnessInstall.fromJson(Json json) => HarnessInstall(
    phase: switch (json['phase']) {
      final v? => HarnessInstallPhase.fromJson(v),
      _ => throw const FormatException('phase'),
    },
    received: switch (json['received']) {
      null => null,
      final v => (v as num).toInt(),
    },
    total: switch (json['total']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final HarnessInstallPhase phase;
  final int? received;
  final int? total;

  Json toJson() => {
    'phase': phase.toJson(),
    if (received != null) 'received': received!,
    if (total != null) 'total': total!,
  };
}

enum HarnessReadinessState {
  ready('ready'),
  updateAvailable('update_available'),
  notInstalled('not_installed'),
  needsEngine('needs_engine');

  const HarnessReadinessState(this.wire);
  final String wire;

  static HarnessReadinessState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown HarnessReadinessState: $value'),
  );

  String toJson() => wire;
}

final class HarnessReadiness {
  const HarnessReadiness({
    required this.id,
    required this.label,
    required this.version,
    required this.installed,
    required this.state,
    this.lastCheck,
    this.image,
    this.previous,
    this.runs,
    this.installing,
  });

  factory HarnessReadiness.fromJson(Json json) => HarnessReadiness(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    installed: switch (json['installed']) {
      null => null,
      final v => v as String,
    },
    state: switch (json['state']) {
      final v? => HarnessReadinessState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    lastCheck: switch (json['lastCheck']) {
      null => null,
      final v => HarnessCheck.fromJson(v as Json),
    },
    image: switch (json['image']) {
      null => null,
      final v => AgentImage.fromJson(v as Json),
    },
    previous: switch (json['previous']) {
      null => null,
      final v => AgentImage.fromJson(v as Json),
    },
    runs: switch (json['runs']) {
      null => null,
      final v => [for (final e in v as List) AgentRun.fromJson(e as Json)],
    },
    installing: switch (json['installing']) {
      null => null,
      final v => HarnessInstall.fromJson(v as Json),
    },
  );

  final String id;
  final String label;
  final String version;
  final String? installed;
  final HarnessReadinessState state;
  final HarnessCheck? lastCheck;
  final AgentImage? image;
  final AgentImage? previous;
  final List<AgentRun>? runs;
  final HarnessInstall? installing;

  Json toJson() => {
    'id': id,
    'label': label,
    'version': version,
    'installed': installed == null ? null : installed!,
    'state': state.toJson(),
    if (lastCheck != null) 'lastCheck': lastCheck!.toJson(),
    if (image != null) 'image': image!.toJson(),
    if (previous != null) 'previous': previous!.toJson(),
    if (runs != null) 'runs': [for (final e in runs!) e.toJson()],
    if (installing != null) 'installing': installing!.toJson(),
  };
}

final class HighlightBookCount {
  const HighlightBookCount({
    required this.id,
    required this.title,
    required this.count,
  });

  factory HighlightBookCount.fromJson(Json json) => HighlightBookCount(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    count: switch (json['count']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('count'),
    },
  );

  final String id;
  final String title;
  final int count;

  Json toJson() => {'id': id, 'title': title, 'count': count};
}

final class HighlightEntry {
  const HighlightEntry({
    required this.id,
    required this.bookId,
    required this.bookTitle,
    this.chapter,
    this.chapterTitle,
    this.href,
    required this.quote,
    this.note,
    this.tags,
    required this.createdAt,
    required this.updatedAt,
  });

  factory HighlightEntry.fromJson(Json json) => HighlightEntry(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    bookId: switch (json['bookId']) {
      final v? => v as String,
      _ => throw const FormatException('bookId'),
    },
    bookTitle: switch (json['bookTitle']) {
      final v? => v as String,
      _ => throw const FormatException('bookTitle'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapterTitle: switch (json['chapterTitle']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    note: switch (json['note']) {
      null => null,
      final v => v as String,
    },
    tags: switch (json['tags']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
  );

  final String id;
  final String bookId;
  final String bookTitle;
  final int? chapter;
  final String? chapterTitle;
  final String? href;
  final String quote;
  final String? note;
  final List<String>? tags;
  final int createdAt;
  final int updatedAt;

  Json toJson() => {
    'id': id,
    'bookId': bookId,
    'bookTitle': bookTitle,
    if (chapter != null) 'chapter': chapter!,
    if (chapterTitle != null) 'chapterTitle': chapterTitle!,
    if (href != null) 'href': href!,
    'quote': quote,
    if (note != null) 'note': note!,
    if (tags != null) 'tags': tags!,
    'createdAt': createdAt,
    'updatedAt': updatedAt,
  };
}

enum HighlightExportRequestFormat {
  markdown('markdown'),
  csv('csv');

  const HighlightExportRequestFormat(this.wire);
  final String wire;

  static HighlightExportRequestFormat fromJson(Object? value) =>
      values.firstWhere(
        (v) => v.wire == value,
        orElse: () => throw FormatException(
          'Unknown HighlightExportRequestFormat: $value',
        ),
      );

  String toJson() => wire;
}

final class HighlightExportRequest {
  const HighlightExportRequest({required this.format, this.filter});

  factory HighlightExportRequest.fromJson(Json json) => HighlightExportRequest(
    format: switch (json['format']) {
      final v? => HighlightExportRequestFormat.fromJson(v),
      _ => throw const FormatException('format'),
    },
    filter: switch (json['filter']) {
      null => null,
      final v => HighlightFilter.fromJson(v as Json),
    },
  );

  final HighlightExportRequestFormat format;
  final HighlightFilter? filter;

  Json toJson() => {
    'format': format.toJson(),
    if (filter != null) 'filter': filter!.toJson(),
  };
}

final class HighlightFilter {
  const HighlightFilter({this.q, this.book, this.tag, this.from, this.to});

  factory HighlightFilter.fromJson(Json json) => HighlightFilter(
    q: switch (json['q']) {
      null => null,
      final v => v as String,
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    tag: switch (json['tag']) {
      null => null,
      final v => v as String,
    },
    from: switch (json['from']) {
      null => null,
      final v => (v as num).toInt(),
    },
    to: switch (json['to']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String? q;
  final String? book;
  final String? tag;
  final int? from;
  final int? to;

  Json toJson() => {
    if (q != null) 'q': q!,
    if (book != null) 'book': book!,
    if (tag != null) 'tag': tag!,
    if (from != null) 'from': from!,
    if (to != null) 'to': to!,
  };
}

final class HighlightPage {
  const HighlightPage({
    required this.highlights,
    this.next,
    this.total,
    this.books,
    this.tags,
  });

  factory HighlightPage.fromJson(Json json) => HighlightPage(
    highlights: switch (json['highlights']) {
      final v? => [
        for (final e in v as List) HighlightEntry.fromJson(e as Json),
      ],
      _ => throw const FormatException('highlights'),
    },
    next: switch (json['next']) {
      null => null,
      final v => v as String,
    },
    total: switch (json['total']) {
      null => null,
      final v => (v as num).toInt(),
    },
    books: switch (json['books']) {
      null => null,
      final v => [
        for (final e in v as List) HighlightBookCount.fromJson(e as Json),
      ],
    },
    tags: switch (json['tags']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final List<HighlightEntry> highlights;
  final String? next;
  final int? total;
  final List<HighlightBookCount>? books;
  final List<String>? tags;

  Json toJson() => {
    'highlights': [for (final e in highlights) e.toJson()],
    if (next != null) 'next': next!,
    if (total != null) 'total': total!,
    if (books != null) 'books': [for (final e in books!) e.toJson()],
    if (tags != null) 'tags': tags!,
  };
}

final class Home {
  const Home({
    this.shelves,
    this.deviceName,
    required this.readerName,
    required this.canRead,
    this.noLibrary,
    this.libraryOffline,
    this.arriving,
    this.arrivingFrom,
    this.silentForAWhile,
    this.featured,
    required this.books,
    required this.notes,
    this.presentation,
    this.reading,
    this.catchUp,
    this.passage,
    this.upNext,
    this.highlight,
  });

  factory Home.fromJson(Json json) => Home(
    shelves: switch (json['shelves']) {
      null => null,
      final v => [for (final e in v as List) HomeShelf.fromJson(e as Json)],
    },
    deviceName: switch (json['deviceName']) {
      null => null,
      final v => v as String,
    },
    readerName: switch (json['readerName']) {
      final v? => v as String,
      _ => throw const FormatException('readerName'),
    },
    canRead: switch (json['canRead']) {
      final v? => v as bool,
      _ => throw const FormatException('canRead'),
    },
    noLibrary: switch (json['noLibrary']) {
      null => null,
      final v => v as bool,
    },
    libraryOffline: switch (json['libraryOffline']) {
      null => null,
      final v => v as bool,
    },
    arriving: switch (json['arriving']) {
      null => null,
      final v => Arriving.fromJson(v),
    },
    arrivingFrom: switch (json['arrivingFrom']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    silentForAWhile: switch (json['silentForAWhile']) {
      null => null,
      final v => v as bool,
    },
    featured: switch (json['featured']) {
      null => null,
      final v => HomeBook.fromJson(v as Json),
    },
    books: switch (json['books']) {
      final v? => [for (final e in v as List) HomeBook.fromJson(e as Json)],
      _ => throw const FormatException('books'),
    },
    notes: switch (json['notes']) {
      final v? => [for (final e in v as List) HomeNote.fromJson(e as Json)],
      _ => throw const FormatException('notes'),
    },
    presentation: switch (json['presentation']) {
      null => null,
      final v => v as Json,
    },
    reading: switch (json['reading']) {
      null => null,
      final v => [for (final e in v as List) HomeBook.fromJson(e as Json)],
    },
    catchUp: switch (json['catchUp']) {
      null => null,
      final v => [for (final e in v as List) CatchUp.fromJson(e as Json)],
    },
    passage: switch (json['passage']) {
      null => null,
      final v => Passage.fromJson(v as Json),
    },
    upNext: switch (json['upNext']) {
      null => null,
      final v => [for (final e in v as List) HomeBook.fromJson(e as Json)],
    },
    highlight: switch (json['highlight']) {
      null => null,
      final v => HomeHighlight.fromJson(v as Json),
    },
  );

  final List<HomeShelf>? shelves;
  final String? deviceName;
  final String readerName;
  final bool canRead;
  final bool? noLibrary;
  final bool? libraryOffline;
  final Arriving? arriving;
  final List<String>? arrivingFrom;
  final bool? silentForAWhile;
  final HomeBook? featured;
  final List<HomeBook> books;
  final List<HomeNote> notes;
  final Json? presentation;
  final List<HomeBook>? reading;
  final List<CatchUp>? catchUp;
  final Passage? passage;
  final List<HomeBook>? upNext;
  final HomeHighlight? highlight;

  Json toJson() => {
    if (shelves != null) 'shelves': [for (final e in shelves!) e.toJson()],
    if (deviceName != null) 'deviceName': deviceName!,
    'readerName': readerName,
    'canRead': canRead,
    if (noLibrary != null) 'noLibrary': noLibrary!,
    if (libraryOffline != null) 'libraryOffline': libraryOffline!,
    if (arriving != null) 'arriving': arriving!.toJson(),
    if (arrivingFrom != null) 'arrivingFrom': arrivingFrom!,
    if (silentForAWhile != null) 'silentForAWhile': silentForAWhile!,
    if (featured != null) 'featured': featured!.toJson(),
    'books': [for (final e in books) e.toJson()],
    'notes': [for (final e in notes) e.toJson()],
    if (presentation != null) 'presentation': presentation!,
    if (reading != null) 'reading': [for (final e in reading!) e.toJson()],
    if (catchUp != null) 'catchUp': [for (final e in catchUp!) e.toJson()],
    if (passage != null) 'passage': passage!.toJson(),
    if (upNext != null) 'upNext': [for (final e in upNext!) e.toJson()],
    if (highlight != null) 'highlight': highlight!.toJson(),
  };
}

enum HomeBookRating {
  loved('loved'),
  liked('liked'),
  not('not');

  const HomeBookRating(this.wire);
  final String wire;

  static HomeBookRating fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown HomeBookRating: $value'),
  );

  String toJson() => wire;
}

enum HomeBookCoverState {
  none('none'),
  replaced('replaced'),
  original('original');

  const HomeBookCoverState(this.wire);
  final String wire;

  static HomeBookCoverState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown HomeBookCoverState: $value'),
  );

  String toJson() => wire;
}

final class HomeBook {
  const HomeBook({
    required this.id,
    required this.title,
    required this.library,
    this.author,
    this.editionId,
    this.sectionHref,
    required this.progressPercent,
    required this.coverPath,
    this.chapter,
    this.chapterTitle,
    this.chapters,
    this.minutesLeft,
    this.minutes,
    this.wordsLeft,
    this.words,
    this.loan,
    this.note,
    this.chapterWordsLeft,
    this.rating,
    this.finishedAt,
    this.authors,
    this.firstPublished,
    this.recording,
    this.coverState,
    this.startedIn,
    this.estimate,
    this.returning,
  });

  factory HomeBook.fromJson(Json json) => HomeBook(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    library: switch (json['library']) {
      final v? => v as String,
      _ => throw const FormatException('library'),
    },
    author: switch (json['author']) {
      null => null,
      final v => v as String,
    },
    editionId: switch (json['editionId']) {
      null => null,
      final v => v as String,
    },
    sectionHref: switch (json['sectionHref']) {
      null => null,
      final v => v as String,
    },
    progressPercent: switch (json['progressPercent']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('progressPercent'),
    },
    coverPath: switch (json['coverPath']) {
      final v? => v as String,
      _ => throw const FormatException('coverPath'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapterTitle: switch (json['chapterTitle']) {
      null => null,
      final v => v as String,
    },
    chapters: switch (json['chapters']) {
      null => null,
      final v => (v as num).toInt(),
    },
    minutesLeft: switch (json['minutesLeft']) {
      null => null,
      final v => (v as num).toInt(),
    },
    minutes: switch (json['minutes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    wordsLeft: switch (json['wordsLeft']) {
      null => null,
      final v => (v as num).toInt(),
    },
    words: switch (json['words']) {
      null => null,
      final v => (v as num).toInt(),
    },
    loan: switch (json['loan']) {
      null => null,
      final v => BorrowedLoan.fromJson(v as Json),
    },
    note: switch (json['note']) {
      null => null,
      final v => v as String,
    },
    chapterWordsLeft: switch (json['chapterWordsLeft']) {
      null => null,
      final v => (v as num).toInt(),
    },
    rating: switch (json['rating']) {
      null => null,
      final v => HomeBookRating.fromJson(v),
    },
    finishedAt: switch (json['finishedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    authors: switch (json['authors']) {
      null => null,
      final v => [for (final e in v as List) BookAuthor.fromJson(e as Json)],
    },
    firstPublished: switch (json['firstPublished']) {
      null => null,
      final v => (v as num).toInt(),
    },
    recording: switch (json['recording']) {
      null => null,
      final v => BookRecording.fromJson(v as Json),
    },
    coverState: switch (json['coverState']) {
      null => null,
      final v => HomeBookCoverState.fromJson(v),
    },
    startedIn: switch (json['startedIn']) {
      null => null,
      final v => v as String,
    },
    estimate: switch (json['estimate']) {
      null => null,
      final v => v as bool,
    },
    returning: switch (json['returning']) {
      null => null,
      final v => HomeReturning.fromJson(v as Json),
    },
  );

  final String id;
  final String title;
  final String library;
  final String? author;
  final String? editionId;
  final String? sectionHref;
  final int progressPercent;
  final String coverPath;
  final int? chapter;
  final String? chapterTitle;
  final int? chapters;
  final int? minutesLeft;
  final int? minutes;
  final int? wordsLeft;
  final int? words;
  final BorrowedLoan? loan;
  final String? note;
  final int? chapterWordsLeft;
  final HomeBookRating? rating;
  final int? finishedAt;
  final List<BookAuthor>? authors;
  final int? firstPublished;
  final BookRecording? recording;
  final HomeBookCoverState? coverState;
  final String? startedIn;
  final bool? estimate;
  final HomeReturning? returning;

  Json toJson() => {
    'id': id,
    'title': title,
    'library': library,
    if (author != null) 'author': author!,
    if (editionId != null) 'editionId': editionId!,
    if (sectionHref != null) 'sectionHref': sectionHref!,
    'progressPercent': progressPercent,
    'coverPath': coverPath,
    if (chapter != null) 'chapter': chapter!,
    if (chapterTitle != null) 'chapterTitle': chapterTitle!,
    if (chapters != null) 'chapters': chapters!,
    if (minutesLeft != null) 'minutesLeft': minutesLeft!,
    if (minutes != null) 'minutes': minutes!,
    if (wordsLeft != null) 'wordsLeft': wordsLeft!,
    if (words != null) 'words': words!,
    if (loan != null) 'loan': loan!.toJson(),
    if (note != null) 'note': note!,
    if (chapterWordsLeft != null) 'chapterWordsLeft': chapterWordsLeft!,
    if (rating != null) 'rating': rating!.toJson(),
    if (finishedAt != null) 'finishedAt': finishedAt!,
    if (authors != null) 'authors': [for (final e in authors!) e.toJson()],
    if (firstPublished != null) 'firstPublished': firstPublished!,
    if (recording != null) 'recording': recording!.toJson(),
    if (coverState != null) 'coverState': coverState!.toJson(),
    if (startedIn != null) 'startedIn': startedIn!,
    if (estimate != null) 'estimate': estimate!,
    if (returning != null) 'returning': returning!.toJson(),
  };
}

final class HomeHighlight {
  const HomeHighlight({
    required this.id,
    required this.quote,
    required this.bookId,
    required this.bookTitle,
    this.author,
    this.chapter,
    this.chapterTitle,
    this.href,
    required this.createdAt,
  });

  factory HomeHighlight.fromJson(Json json) => HomeHighlight(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    bookId: switch (json['bookId']) {
      final v? => v as String,
      _ => throw const FormatException('bookId'),
    },
    bookTitle: switch (json['bookTitle']) {
      final v? => v as String,
      _ => throw const FormatException('bookTitle'),
    },
    author: switch (json['author']) {
      null => null,
      final v => v as String,
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapterTitle: switch (json['chapterTitle']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
  );

  final String id;
  final String quote;
  final String bookId;
  final String bookTitle;
  final String? author;
  final int? chapter;
  final String? chapterTitle;
  final String? href;
  final int createdAt;

  Json toJson() => {
    'id': id,
    'quote': quote,
    'bookId': bookId,
    'bookTitle': bookTitle,
    if (author != null) 'author': author!,
    if (chapter != null) 'chapter': chapter!,
    if (chapterTitle != null) 'chapterTitle': chapterTitle!,
    if (href != null) 'href': href!,
    'createdAt': createdAt,
  };
}

enum HomeNoteKind {
  study('study'),
  highlight('highlight'),
  note('note');

  const HomeNoteKind(this.wire);
  final String wire;

  static HomeNoteKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown HomeNoteKind: $value'),
  );

  String toJson() => wire;
}

enum HomeNotePlacement {
  review('review'),
  left('left');

  const HomeNotePlacement(this.wire);
  final String wire;

  static HomeNotePlacement fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown HomeNotePlacement: $value'),
  );

  String toJson() => wire;
}

final class HomeNote {
  const HomeNote({
    required this.id,
    required this.title,
    required this.bookTitle,
    required this.chapter,
    required this.body,
    required this.createdAt,
    this.kind,
    this.quote,
    this.bookId,
    this.href,
    this.revision,
    this.review,
    this.placement,
  });

  factory HomeNote.fromJson(Json json) => HomeNote(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    bookTitle: switch (json['bookTitle']) {
      final v? => v as String,
      _ => throw const FormatException('bookTitle'),
    },
    chapter: switch (json['chapter']) {
      final v? => v as String,
      _ => throw const FormatException('chapter'),
    },
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    kind: switch (json['kind']) {
      null => null,
      final v => HomeNoteKind.fromJson(v),
    },
    quote: switch (json['quote']) {
      null => null,
      final v => v as String,
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    revision: switch (json['revision']) {
      null => null,
      final v => (v as num).toInt(),
    },
    review: switch (json['review']) {
      null => null,
      final v => CardReview.fromJson(v as Json),
    },
    placement: switch (json['placement']) {
      null => null,
      final v => HomeNotePlacement.fromJson(v),
    },
  );

  final String id;
  final String title;
  final String bookTitle;
  final String chapter;
  final String body;
  final int createdAt;
  final HomeNoteKind? kind;
  final String? quote;
  final String? bookId;
  final String? href;
  final int? revision;
  final CardReview? review;
  final HomeNotePlacement? placement;

  Json toJson() => {
    'id': id,
    'title': title,
    'bookTitle': bookTitle,
    'chapter': chapter,
    'body': body,
    'createdAt': createdAt,
    if (kind != null) 'kind': kind!.toJson(),
    if (quote != null) 'quote': quote!,
    if (bookId != null) 'bookId': bookId!,
    if (href != null) 'href': href!,
    if (revision != null) 'revision': revision!,
    if (review != null) 'review': review!.toJson(),
    if (placement != null) 'placement': placement!.toJson(),
  };
}

final class HomeReturning {
  const HomeReturning({
    this.lastReadAt,
    required this.minutesRead,
    required this.again,
    this.stopped,
    this.sentence,
  });

  factory HomeReturning.fromJson(Json json) => HomeReturning(
    lastReadAt: switch (json['lastReadAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    minutesRead: switch (json['minutesRead']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('minutesRead'),
    },
    again: switch (json['again']) {
      final v? => v as bool,
      _ => throw const FormatException('again'),
    },
    stopped: switch (json['stopped']) {
      null => null,
      final v => CatchUpPlace.fromJson(v as Json),
    },
    sentence: switch (json['sentence']) {
      null => null,
      final v => v as String,
    },
  );

  final int? lastReadAt;
  final int minutesRead;
  final bool again;
  final CatchUpPlace? stopped;
  final String? sentence;

  Json toJson() => {
    if (lastReadAt != null) 'lastReadAt': lastReadAt!,
    'minutesRead': minutesRead,
    'again': again,
    if (stopped != null) 'stopped': stopped!.toJson(),
    if (sentence != null) 'sentence': sentence!,
  };
}

enum HomeShelfId {
  borrowed('borrowed'),
  series('series'),
  authors('authors'),
  short('short'),
  shelf('shelf'),
  because('because'),
  season('season');

  const HomeShelfId(this.wire);
  final String wire;

  static HomeShelfId fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown HomeShelfId: $value'),
  );

  String toJson() => wire;
}

enum HomeShelfAccent {
  ember('ember'),
  amber('amber'),
  pine('pine'),
  frost('frost'),
  rose('rose'),
  bloom('bloom'),
  tide('tide'),
  ink('ink');

  const HomeShelfAccent(this.wire);
  final String wire;

  static HomeShelfAccent fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown HomeShelfAccent: $value'),
  );

  String toJson() => wire;
}

final class HomeShelf {
  const HomeShelf({
    required this.id,
    required this.title,
    this.why,
    this.theme,
    this.accent,
    this.lead,
    required this.books,
  });

  factory HomeShelf.fromJson(Json json) => HomeShelf(
    id: switch (json['id']) {
      final v? => HomeShelfId.fromJson(v),
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    why: switch (json['why']) {
      null => null,
      final v => v as String,
    },
    theme: switch (json['theme']) {
      null => null,
      final v => v as String,
    },
    accent: switch (json['accent']) {
      null => null,
      final v => HomeShelfAccent.fromJson(v),
    },
    lead: switch (json['lead']) {
      null => null,
      final v => v as bool,
    },
    books: switch (json['books']) {
      final v? => [for (final e in v as List) HomeBook.fromJson(e as Json)],
      _ => throw const FormatException('books'),
    },
  );

  final HomeShelfId id;
  final String title;
  final String? why;
  final String? theme;
  final HomeShelfAccent? accent;
  final bool? lead;
  final List<HomeBook> books;

  Json toJson() => {
    'id': id.toJson(),
    'title': title,
    if (why != null) 'why': why!,
    if (theme != null) 'theme': theme!,
    if (accent != null) 'accent': accent!.toJson(),
    if (lead != null) 'lead': lead!,
    'books': [for (final e in books) e.toJson()],
  };
}

final class HouseholdDevice {
  const HouseholdDevice({
    required this.id,
    this.name_,
    required this.kind,
    this.lastActiveAt,
  });

  factory HouseholdDevice.fromJson(Json json) => HouseholdDevice(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      null => null,
      final v => v as String,
    },
    kind: switch (json['kind']) {
      final v? => SignedInDeviceKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    lastActiveAt: switch (json['lastActiveAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String id;
  final String? name_;
  final SignedInDeviceKind kind;
  final int? lastActiveAt;

  Json toJson() => {
    'id': id,
    if (name_ != null) 'name': name_!,
    'kind': kind.toJson(),
    if (lastActiveAt != null) 'lastActiveAt': lastActiveAt!,
  };
}

final class HouseholdDevices {
  const HouseholdDevices({required this.devices});

  factory HouseholdDevices.fromJson(Json json) => HouseholdDevices(
    devices: switch (json['devices']) {
      final v? => [
        for (final e in v as List) HouseholdDevice.fromJson(e as Json),
      ],
      _ => throw const FormatException('devices'),
    },
  );

  final List<HouseholdDevice> devices;

  Json toJson() => {
    'devices': [for (final e in devices) e.toJson()],
  };
}

enum IdentitySetupSource {
  environment('environment'),
  admin('admin');

  const IdentitySetupSource(this.wire);
  final String wire;

  static IdentitySetupSource fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown IdentitySetupSource: $value'),
  );

  String toJson() => wire;
}

final class IdentitySetup {
  const IdentitySetup({
    this.source,
    this.issuer,
    this.clientId,
    this.name_,
    this.hasSecret,
    this.roleClaim,
    this.adminGroups,
    this.readerGroups,
    required this.redirectUri,
    required this.logoutUri,
    this.passwordSignIn,
    this.passwordSignInForced,
    this.groups,
  });

  factory IdentitySetup.fromJson(Json json) => IdentitySetup(
    source: switch (json['source']) {
      null => null,
      final v => IdentitySetupSource.fromJson(v),
    },
    issuer: switch (json['issuer']) {
      null => null,
      final v => v as String,
    },
    clientId: switch (json['clientId']) {
      null => null,
      final v => v as String,
    },
    name_: switch (json['name']) {
      null => null,
      final v => v as String,
    },
    hasSecret: switch (json['hasSecret']) {
      null => null,
      final v => v as bool,
    },
    roleClaim: switch (json['roleClaim']) {
      null => null,
      final v => v as String,
    },
    adminGroups: switch (json['adminGroups']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    readerGroups: switch (json['readerGroups']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    redirectUri: switch (json['redirectUri']) {
      final v? => v as String,
      _ => throw const FormatException('redirectUri'),
    },
    logoutUri: switch (json['logoutUri']) {
      final v? => v as String,
      _ => throw const FormatException('logoutUri'),
    },
    passwordSignIn: switch (json['passwordSignIn']) {
      null => null,
      final v => v as bool,
    },
    passwordSignInForced: switch (json['passwordSignInForced']) {
      null => null,
      final v => v as bool,
    },
    groups: switch (json['groups']) {
      null => null,
      final v => [
        for (final e in v as List) GroupPermission.fromJson(e as Json),
      ],
    },
  );

  final IdentitySetupSource? source;
  final String? issuer;
  final String? clientId;
  final String? name_;
  final bool? hasSecret;
  final String? roleClaim;
  final List<String>? adminGroups;
  final List<String>? readerGroups;
  final String redirectUri;
  final String logoutUri;
  final bool? passwordSignIn;
  final bool? passwordSignInForced;
  final List<GroupPermission>? groups;

  Json toJson() => {
    if (source != null) 'source': source!.toJson(),
    if (issuer != null) 'issuer': issuer!,
    if (clientId != null) 'clientId': clientId!,
    if (name_ != null) 'name': name_!,
    if (hasSecret != null) 'hasSecret': hasSecret!,
    if (roleClaim != null) 'roleClaim': roleClaim!,
    if (adminGroups != null) 'adminGroups': adminGroups!,
    if (readerGroups != null) 'readerGroups': readerGroups!,
    'redirectUri': redirectUri,
    'logoutUri': logoutUri,
    if (passwordSignIn != null) 'passwordSignIn': passwordSignIn!,
    if (passwordSignInForced != null)
      'passwordSignInForced': passwordSignInForced!,
    if (groups != null) 'groups': [for (final e in groups!) e.toJson()],
  };
}

final class IdentitySetupChange {
  const IdentitySetupChange({
    required this.issuer,
    required this.clientId,
    this.clientSecret,
    required this.name_,
    this.roleClaim,
    this.adminGroups,
    this.readerGroups,
  });

  factory IdentitySetupChange.fromJson(Json json) => IdentitySetupChange(
    issuer: switch (json['issuer']) {
      final v? => v as String,
      _ => throw const FormatException('issuer'),
    },
    clientId: switch (json['clientId']) {
      final v? => v as String,
      _ => throw const FormatException('clientId'),
    },
    clientSecret: switch (json['clientSecret']) {
      null => null,
      final v => v as String,
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    roleClaim: switch (json['roleClaim']) {
      null => null,
      final v => v as String,
    },
    adminGroups: switch (json['adminGroups']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    readerGroups: switch (json['readerGroups']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final String issuer;
  final String clientId;
  final String? clientSecret;
  final String name_;
  final String? roleClaim;
  final List<String>? adminGroups;
  final List<String>? readerGroups;

  Json toJson() => {
    'issuer': issuer,
    'clientId': clientId,
    if (clientSecret != null) 'clientSecret': clientSecret!,
    'name': name_,
    if (roleClaim != null) 'roleClaim': roleClaim!,
    if (adminGroups != null) 'adminGroups': adminGroups!,
    if (readerGroups != null) 'readerGroups': readerGroups!,
  };
}

final class ImportReport {
  const ImportReport({
    this.notes,
    this.bookmarks,
    this.places,
    this.marks,
    this.ratings,
    this.chapters,
    this.readingTime,
    this.finishes,
    this.goals,
    this.shelves,
    this.music,
    this.pages,
    this.alreadyHere,
    this.missingBooks,
    this.unplaced,
  });

  factory ImportReport.fromJson(Json json) => ImportReport(
    notes: switch (json['notes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    bookmarks: switch (json['bookmarks']) {
      null => null,
      final v => (v as num).toInt(),
    },
    places: switch (json['places']) {
      null => null,
      final v => (v as num).toInt(),
    },
    marks: switch (json['marks']) {
      null => null,
      final v => (v as num).toInt(),
    },
    ratings: switch (json['ratings']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapters: switch (json['chapters']) {
      null => null,
      final v => (v as num).toInt(),
    },
    readingTime: switch (json['readingTime']) {
      null => null,
      final v => (v as num).toInt(),
    },
    finishes: switch (json['finishes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    goals: switch (json['goals']) {
      null => null,
      final v => (v as num).toInt(),
    },
    shelves: switch (json['shelves']) {
      null => null,
      final v => (v as num).toInt(),
    },
    music: switch (json['music']) {
      null => null,
      final v => (v as num).toInt(),
    },
    pages: switch (json['pages']) {
      null => null,
      final v => (v as num).toInt(),
    },
    alreadyHere: switch (json['alreadyHere']) {
      null => null,
      final v => (v as num).toInt(),
    },
    missingBooks: switch (json['missingBooks']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    unplaced: switch (json['unplaced']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final int? notes;
  final int? bookmarks;
  final int? places;
  final int? marks;
  final int? ratings;
  final int? chapters;
  final int? readingTime;
  final int? finishes;
  final int? goals;
  final int? shelves;
  final int? music;
  final int? pages;
  final int? alreadyHere;
  final List<String>? missingBooks;
  final List<String>? unplaced;

  Json toJson() => {
    if (notes != null) 'notes': notes!,
    if (bookmarks != null) 'bookmarks': bookmarks!,
    if (places != null) 'places': places!,
    if (marks != null) 'marks': marks!,
    if (ratings != null) 'ratings': ratings!,
    if (chapters != null) 'chapters': chapters!,
    if (readingTime != null) 'readingTime': readingTime!,
    if (finishes != null) 'finishes': finishes!,
    if (goals != null) 'goals': goals!,
    if (shelves != null) 'shelves': shelves!,
    if (music != null) 'music': music!,
    if (pages != null) 'pages': pages!,
    if (alreadyHere != null) 'alreadyHere': alreadyHere!,
    if (missingBooks != null) 'missingBooks': missingBooks!,
    if (unplaced != null) 'unplaced': unplaced!,
  };
}

final class Inbox {
  const Inbox({required this.items, required this.unread});

  factory Inbox.fromJson(Json json) => Inbox(
    items: switch (json['items']) {
      final v? => [for (final e in v as List) InboxItem.fromJson(e as Json)],
      _ => throw const FormatException('items'),
    },
    unread: switch (json['unread']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('unread'),
    },
  );

  final List<InboxItem> items;
  final int unread;

  Json toJson() => {
    'items': [for (final e in items) e.toJson()],
    'unread': unread,
  };
}

enum InboxItemKind {
  book('book'),
  books('books'),
  xray('xray'),
  admin('admin'),
  reply('reply'),
  loan('loan'),
  draft('draft'),
  security('security');

  const InboxItemKind(this.wire);
  final String wire;

  static InboxItemKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown InboxItemKind: $value'),
  );

  String toJson() => wire;
}

final class InboxItem {
  const InboxItem({
    required this.id,
    required this.kind,
    required this.title,
    required this.body,
    this.bookId,
    required this.at,
    required this.unread,
    this.waitsFor,
    this.deviceId,
  });

  factory InboxItem.fromJson(Json json) => InboxItem(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => InboxItemKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    unread: switch (json['unread']) {
      final v? => v as bool,
      _ => throw const FormatException('unread'),
    },
    waitsFor: switch (json['waitsFor']) {
      null => null,
      final v => (v as num).toInt(),
    },
    deviceId: switch (json['deviceId']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final InboxItemKind kind;
  final String title;
  final String body;
  final String? bookId;
  final int at;
  final bool unread;
  final int? waitsFor;
  final String? deviceId;

  Json toJson() => {
    'id': id,
    'kind': kind.toJson(),
    'title': title,
    'body': body,
    if (bookId != null) 'bookId': bookId!,
    'at': at,
    'unread': unread,
    if (waitsFor != null) 'waitsFor': waitsFor!,
    if (deviceId != null) 'deviceId': deviceId!,
  };
}

final class IntelligenceChange {
  const IntelligenceChange({required this.revision, required this.settings});

  factory IntelligenceChange.fromJson(Json json) => IntelligenceChange(
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    settings: switch (json['settings']) {
      final v? => IntelligencePreferences.fromJson(v as Json),
      _ => throw const FormatException('settings'),
    },
  );

  final int revision;
  final IntelligencePreferences settings;

  Json toJson() => {'revision': revision, 'settings': settings.toJson()};
}

final class IntelligencePreferences {
  const IntelligencePreferences({
    this.defaultModel,
    this.tasks,
    this.favorites,
    this.localOnly,
    this.rankFavorites = false,
    this.openRouterFreeOnly = true,
    this.openRouterFreeModel,
    this.openRouterFreeAcceptedAt,
    this.chatFavorites,
    this.keepNotes = true,
    this.askAboutChapters,
  });

  factory IntelligencePreferences.fromJson(
    Json json,
  ) => IntelligencePreferences(
    defaultModel: switch (json['defaultModel']) {
      null => null,
      final v => v as String,
    },
    tasks: switch (json['tasks']) {
      null => null,
      final v => {
        for (final e in (v as Map).entries) e.key as String: e.value as String,
      },
    },
    favorites: switch (json['favorites']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    localOnly: switch (json['localOnly']) {
      null => null,
      final v => v as bool,
    },
    rankFavorites: switch (json['rankFavorites']) {
      null => false,
      final v => v as bool,
    },
    openRouterFreeOnly: switch (json['openRouterFreeOnly']) {
      null => true,
      final v => v as bool,
    },
    openRouterFreeModel: switch (json['openRouterFreeModel']) {
      null => null,
      final v => v as String,
    },
    openRouterFreeAcceptedAt: switch (json['openRouterFreeAcceptedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chatFavorites: switch (json['chatFavorites']) {
      null => null,
      final v => [for (final e in v as List) AiModelChoice.fromJson(e as Json)],
    },
    keepNotes: switch (json['keepNotes']) {
      null => true,
      final v => v as bool,
    },
    askAboutChapters: switch (json['askAboutChapters']) {
      null => null,
      final v => v as bool,
    },
  );

  final String? defaultModel;
  final Map<String, String>? tasks;
  final List<String>? favorites;
  final bool? localOnly;
  final bool rankFavorites;
  final bool openRouterFreeOnly;
  final String? openRouterFreeModel;
  final int? openRouterFreeAcceptedAt;
  final List<AiModelChoice>? chatFavorites;
  final bool keepNotes;
  final bool? askAboutChapters;

  Json toJson() => {
    if (defaultModel != null) 'defaultModel': defaultModel!,
    if (tasks != null) 'tasks': tasks!,
    if (favorites != null) 'favorites': favorites!,
    if (localOnly != null) 'localOnly': localOnly!,
    'rankFavorites': rankFavorites,
    'openRouterFreeOnly': openRouterFreeOnly,
    if (openRouterFreeModel != null)
      'openRouterFreeModel': openRouterFreeModel!,
    if (openRouterFreeAcceptedAt != null)
      'openRouterFreeAcceptedAt': openRouterFreeAcceptedAt!,
    if (chatFavorites != null)
      'chatFavorites': [for (final e in chatFavorites!) e.toJson()],
    'keepNotes': keepNotes,
    if (askAboutChapters != null) 'askAboutChapters': askAboutChapters!,
  };
}

final class IntelligenceState {
  const IntelligenceState({
    this.revision,
    this.settings,
    this.models,
    this.recent,
    this.localState,
    this.bookPrivate,
    this.bookRevision,
    this.usage,
    this.reviews,
    this.automaticModelId,
  });

  factory IntelligenceState.fromJson(Json json) => IntelligenceState(
    revision: switch (json['revision']) {
      null => null,
      final v => (v as num).toInt(),
    },
    settings: switch (json['settings']) {
      null => null,
      final v => IntelligencePreferences.fromJson(v as Json),
    },
    models: switch (json['models']) {
      null => null,
      final v => [for (final e in v as List) ModelOption.fromJson(e as Json)],
    },
    recent: switch (json['recent']) {
      null => null,
      final v => [for (final e in v as List) ModelReceipt.fromJson(e as Json)],
    },
    localState: switch (json['localState']) {
      null => null,
      final v => v as String,
    },
    bookPrivate: switch (json['bookPrivate']) {
      null => null,
      final v => v as bool,
    },
    bookRevision: switch (json['bookRevision']) {
      null => null,
      final v => (v as num).toInt(),
    },
    usage: switch (json['usage']) {
      null => null,
      final v => UsageSummary.fromJson(v as Json),
    },
    reviews: switch (json['reviews']) {
      null => null,
      final v => [for (final e in v as List) ModelReview.fromJson(e as Json)],
    },
    automaticModelId: switch (json['automaticModelId']) {
      null => null,
      final v => v as String,
    },
  );

  final int? revision;
  final IntelligencePreferences? settings;
  final List<ModelOption>? models;
  final List<ModelReceipt>? recent;
  final String? localState;
  final bool? bookPrivate;
  final int? bookRevision;
  final UsageSummary? usage;
  final List<ModelReview>? reviews;
  final String? automaticModelId;

  Json toJson() => {
    if (revision != null) 'revision': revision!,
    if (settings != null) 'settings': settings!.toJson(),
    if (models != null) 'models': [for (final e in models!) e.toJson()],
    if (recent != null) 'recent': [for (final e in recent!) e.toJson()],
    if (localState != null) 'localState': localState!,
    if (bookPrivate != null) 'bookPrivate': bookPrivate!,
    if (bookRevision != null) 'bookRevision': bookRevision!,
    if (usage != null) 'usage': usage!.toJson(),
    if (reviews != null) 'reviews': [for (final e in reviews!) e.toJson()],
    if (automaticModelId != null) 'automaticModelId': automaticModelId!,
  };
}

final class LendInput {
  const LendInput({required this.borrower});

  factory LendInput.fromJson(Json json) => LendInput(
    borrower: switch (json['borrower']) {
      final v? => v as String,
      _ => throw const FormatException('borrower'),
    },
  );

  final String borrower;

  Json toJson() => {'borrower': borrower};
}

final class LentLoan {
  const LentLoan({
    required this.id,
    required this.borrower,
    required this.dueAt,
  });

  factory LentLoan.fromJson(Json json) => LentLoan(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    borrower: switch (json['borrower']) {
      final v? => v as String,
      _ => throw const FormatException('borrower'),
    },
    dueAt: switch (json['dueAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('dueAt'),
    },
  );

  final String id;
  final String borrower;
  final int dueAt;

  Json toJson() => {'id': id, 'borrower': borrower, 'dueAt': dueAt};
}

final class LetterAt {
  const LetterAt({required this.letter, required this.at});

  factory LetterAt.fromJson(Json json) => LetterAt(
    letter: switch (json['letter']) {
      final v? => v as String,
      _ => throw const FormatException('letter'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
  );

  final String letter;
  final int at;

  Json toJson() => {'letter': letter, 'at': at};
}

enum LibraryAccountState {
  linked('linked'),
  needsRelink('needs_relink'),
  notLinked('not_linked');

  const LibraryAccountState(this.wire);
  final String wire;

  static LibraryAccountState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown LibraryAccountState: $value'),
  );

  String toJson() => wire;
}

final class LibraryAccount {
  const LibraryAccount({
    required this.id,
    required this.name_,
    required this.credential,
    required this.state,
    this.account,
    this.linkedAt,
  });

  factory LibraryAccount.fromJson(Json json) => LibraryAccount(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    credential: switch (json['credential']) {
      final v? => v as String,
      _ => throw const FormatException('credential'),
    },
    state: switch (json['state']) {
      final v? => LibraryAccountState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    account: switch (json['account']) {
      null => null,
      final v => v as String,
    },
    linkedAt: switch (json['linkedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String id;
  final String name_;
  final String credential;
  final LibraryAccountState state;
  final String? account;
  final int? linkedAt;

  Json toJson() => {
    'id': id,
    'name': name_,
    'credential': credential,
    'state': state.toJson(),
    if (account != null) 'account': account!,
    if (linkedAt != null) 'linkedAt': linkedAt!,
  };
}

final class LibraryAccounts {
  const LibraryAccounts({required this.libraries});

  factory LibraryAccounts.fromJson(Json json) => LibraryAccounts(
    libraries: switch (json['libraries']) {
      final v? => [
        for (final e in v as List) LibraryAccount.fromJson(e as Json),
      ],
      _ => throw const FormatException('libraries'),
    },
  );

  final List<LibraryAccount> libraries;

  Json toJson() => {
    'libraries': [for (final e in libraries) e.toJson()],
  };
}

final class LibraryChange {
  const LibraryChange({this.enabled, this.readerAccounts});

  factory LibraryChange.fromJson(Json json) => LibraryChange(
    enabled: switch (json['enabled']) {
      null => null,
      final v => v as bool,
    },
    readerAccounts: switch (json['readerAccounts']) {
      null => null,
      final v => v as bool,
    },
  );

  final bool? enabled;
  final bool? readerAccounts;

  Json toJson() => {
    if (enabled != null) 'enabled': enabled!,
    if (readerAccounts != null) 'readerAccounts': readerAccounts!,
  };
}

final class LibraryConfiguration {
  const LibraryConfiguration({required this.origin, required this.authKey});

  factory LibraryConfiguration.fromJson(Json json) => LibraryConfiguration(
    origin: switch (json['origin']) {
      final v? => v as String,
      _ => throw const FormatException('origin'),
    },
    authKey: switch (json['authKey']) {
      final v? => v as String,
      _ => throw const FormatException('authKey'),
    },
  );

  final String origin;
  final String authKey;

  Json toJson() => {'origin': origin, 'authKey': authKey};
}

final class LibraryConfigured {
  const LibraryConfigured({
    required this.version,
    required this.configured,
    this.found,
  });

  factory LibraryConfigured.fromJson(Json json) => LibraryConfigured(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    configured: switch (json['configured']) {
      final v? => v as bool,
      _ => throw const FormatException('configured'),
    },
    found: switch (json['found']) {
      null => null,
      final v => SetupFound.fromJson(v as Json),
    },
  );

  final String version;
  final bool configured;
  final SetupFound? found;

  Json toJson() => {
    'version': version,
    'configured': configured,
    if (found != null) 'found': found!.toJson(),
  };
}

final class LibraryKind {
  const LibraryKind({
    required this.id,
    required this.name_,
    required this.location,
    required this.example,
    this.credential,
    this.accounts = false,
    this.plugin,
  });

  factory LibraryKind.fromJson(Json json) => LibraryKind(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    location: switch (json['location']) {
      final v? => v as String,
      _ => throw const FormatException('location'),
    },
    example: switch (json['example']) {
      final v? => v as String,
      _ => throw const FormatException('example'),
    },
    credential: switch (json['credential']) {
      null => null,
      final v => v as String,
    },
    accounts: switch (json['accounts']) {
      null => false,
      final v => v as bool,
    },
    plugin: switch (json['plugin']) {
      null => null,
      final v => PluginNeed.fromJson(v as Json),
    },
  );

  final String id;
  final String name_;
  final String location;
  final String example;
  final String? credential;
  final bool accounts;
  final PluginNeed? plugin;

  Json toJson() => {
    'id': id,
    'name': name_,
    'location': location,
    'example': example,
    if (credential != null) 'credential': credential!,
    'accounts': accounts,
    if (plugin != null) 'plugin': plugin!.toJson(),
  };
}

final class LibraryOrder {
  const LibraryOrder({required this.ids});

  factory LibraryOrder.fromJson(Json json) => LibraryOrder(
    ids: switch (json['ids']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('ids'),
    },
  );

  final List<String> ids;

  Json toJson() => {'ids': ids};
}

final class LibraryPlace {
  const LibraryPlace({
    required this.name_,
    required this.href,
    required this.offset,
    required this.progressPercent,
    this.chapterTitle,
    required this.readAt,
  });

  factory LibraryPlace.fromJson(Json json) => LibraryPlace(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    progressPercent: switch (json['progressPercent']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('progressPercent'),
    },
    chapterTitle: switch (json['chapterTitle']) {
      null => null,
      final v => v as String,
    },
    readAt: switch (json['readAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('readAt'),
    },
  );

  final String name_;
  final String href;
  final int offset;
  final int progressPercent;
  final String? chapterTitle;
  final int readAt;

  Json toJson() => {
    'name': name_,
    'href': href,
    'offset': offset,
    'progressPercent': progressPercent,
    if (chapterTitle != null) 'chapterTitle': chapterTitle!,
    'readAt': readAt,
  };
}

final class LoanCandidate {
  const LoanCandidate({required this.id, required this.name_});

  factory LoanCandidate.fromJson(Json json) => LoanCandidate(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
  );

  final String id;
  final String name_;

  Json toJson() => {'id': id, 'name': name_};
}

final class LocalProviderGrant {
  const LocalProviderGrant({
    required this.id,
    required this.name_,
    required this.allowed,
    this.canSchedule,
  });

  factory LocalProviderGrant.fromJson(Json json) => LocalProviderGrant(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    allowed: switch (json['allowed']) {
      final v? => v as bool,
      _ => throw const FormatException('allowed'),
    },
    canSchedule: switch (json['canSchedule']) {
      null => null,
      final v => v as bool,
    },
  );

  final String id;
  final String name_;
  final bool allowed;
  final bool? canSchedule;

  Json toJson() => {
    'id': id,
    'name': name_,
    'allowed': allowed,
    if (canSchedule != null) 'canSchedule': canSchedule!,
  };
}

final class LocalProviderGrantUpdate {
  const LocalProviderGrantUpdate({required this.allowed, this.canSchedule});

  factory LocalProviderGrantUpdate.fromJson(Json json) =>
      LocalProviderGrantUpdate(
        allowed: switch (json['allowed']) {
          final v? => v as bool,
          _ => throw const FormatException('allowed'),
        },
        canSchedule: switch (json['canSchedule']) {
          null => null,
          final v => v as bool,
        },
      );

  final bool allowed;
  final bool? canSchedule;

  Json toJson() => {
    'allowed': allowed,
    if (canSchedule != null) 'canSchedule': canSchedule!,
  };
}

final class Marketplace {
  const Marketplace({required this.items, required this.unread});

  factory Marketplace.fromJson(Json json) => Marketplace(
    items: switch (json['items']) {
      final v? => [
        for (final e in v as List) MarketplaceItem.fromJson(e as Json),
      ],
      _ => throw const FormatException('items'),
    },
    unread: switch (json['unread']) {
      final v? => [
        for (final e in v as List) MarketplaceUnread.fromJson(e as Json),
      ],
      _ => throw const FormatException('unread'),
    },
  );

  final List<MarketplaceItem> items;
  final List<MarketplaceUnread> unread;

  Json toJson() => {
    'items': [for (final e in items) e.toJson()],
    'unread': [for (final e in unread) e.toJson()],
  };
}

enum MarketplaceCategory {
  ai('AI'),
  voices('VOICES'),
  libraries('LIBRARIES'),
  bookDetails('BOOK_DETAILS'),
  other('OTHER');

  const MarketplaceCategory(this.wire);
  final String wire;

  static MarketplaceCategory fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown MarketplaceCategory: $value'),
  );

  String toJson() => wire;
}

final class MarketplaceGet {
  const MarketplaceGet({
    this.receipt,
    required this.version,
    required this.permissions,
    this.registry,
    this.terms,
    required this.allow,
  });

  factory MarketplaceGet.fromJson(Json json) => MarketplaceGet(
    receipt: switch (json['receipt']) {
      null => null,
      final v => v as String,
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    permissions: switch (json['permissions']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('permissions'),
    },
    registry: switch (json['registry']) {
      null => null,
      final v => v as String,
    },
    terms: switch (json['terms']) {
      null => null,
      final v => v as String,
    },
    allow: switch (json['allow']) {
      final v? => v as bool,
      _ => throw const FormatException('allow'),
    },
  );

  final String? receipt;
  final String version;
  final List<String> permissions;
  final String? registry;
  final String? terms;
  final bool allow;

  Json toJson() => {
    if (receipt != null) 'receipt': receipt!,
    'version': version,
    'permissions': permissions,
    if (registry != null) 'registry': registry!,
    if (terms != null) 'terms': terms!,
    'allow': allow,
  };
}

final class MarketplaceItem {
  const MarketplaceItem({
    this.release,
    required this.id,
    required this.name_,
    required this.icon,
    required this.category,
    required this.summary,
    required this.maker,
    required this.version,
    this.installed,
    required this.size,
    required this.gets,
    required this.know,
    required this.sees,
    this.stops,
    this.keeps,
    this.missing,
    this.data,
    required this.permissions,
    required this.reviewed,
    this.registry,
    this.program,
    required this.state,
    this.problem,
    required this.asks,
    this.progress,
  });

  factory MarketplaceItem.fromJson(Json json) => MarketplaceItem(
    release: switch (json['release']) {
      null => null,
      final v => MarketplaceRelease.fromJson(v as Json),
    },
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    icon: switch (json['icon']) {
      final v? => v as String,
      _ => throw const FormatException('icon'),
    },
    category: switch (json['category']) {
      final v? => MarketplaceCategory.fromJson(v),
      _ => throw const FormatException('category'),
    },
    summary: switch (json['summary']) {
      final v? => v as String,
      _ => throw const FormatException('summary'),
    },
    maker: switch (json['maker']) {
      final v? => v as String,
      _ => throw const FormatException('maker'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    installed: switch (json['installed']) {
      null => null,
      final v => v as String,
    },
    size: switch (json['size']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('size'),
    },
    gets: switch (json['gets']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('gets'),
    },
    know: switch (json['know']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('know'),
    },
    sees: switch (json['sees']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('sees'),
    },
    stops: switch (json['stops']) {
      null => null,
      final v => v as String,
    },
    keeps: switch (json['keeps']) {
      null => null,
      final v => v as bool,
    },
    missing: switch (json['missing']) {
      null => null,
      final v => v as bool,
    },
    data: switch (json['data']) {
      null => null,
      final v => PluginData.fromJson(v as Json),
    },
    permissions: switch (json['permissions']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('permissions'),
    },
    reviewed: switch (json['reviewed']) {
      final v? => v as bool,
      _ => throw const FormatException('reviewed'),
    },
    registry: switch (json['registry']) {
      null => null,
      final v => v as String,
    },
    program: switch (json['program']) {
      null => null,
      final v => MarketplaceProgram.fromJson(v as Json),
    },
    state: switch (json['state']) {
      final v? => MarketplaceState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => v as String,
    },
    asks: switch (json['asks']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('asks'),
    },
    progress: switch (json['progress']) {
      null => null,
      final v => MarketplaceProgress.fromJson(v as Json),
    },
  );

  final MarketplaceRelease? release;
  final String id;
  final String name_;
  final String icon;
  final MarketplaceCategory category;
  final String summary;
  final String maker;
  final String version;
  final String? installed;
  final int size;
  final List<String> gets;
  final List<String> know;
  final List<String> sees;
  final String? stops;
  final bool? keeps;
  final bool? missing;
  final PluginData? data;
  final List<String> permissions;
  final bool reviewed;
  final String? registry;
  final MarketplaceProgram? program;
  final MarketplaceState state;
  final String? problem;
  final List<String> asks;
  final MarketplaceProgress? progress;

  Json toJson() => {
    if (release != null) 'release': release!.toJson(),
    'id': id,
    'name': name_,
    'icon': icon,
    'category': category.toJson(),
    'summary': summary,
    'maker': maker,
    'version': version,
    if (installed != null) 'installed': installed!,
    'size': size,
    'gets': gets,
    'know': know,
    'sees': sees,
    if (stops != null) 'stops': stops!,
    if (keeps != null) 'keeps': keeps!,
    if (missing != null) 'missing': missing!,
    if (data != null) 'data': data!.toJson(),
    'permissions': permissions,
    'reviewed': reviewed,
    if (registry != null) 'registry': registry!,
    if (program != null) 'program': program!.toJson(),
    'state': state.toJson(),
    if (problem != null) 'problem': problem!,
    'asks': asks,
    if (progress != null) 'progress': progress!.toJson(),
  };
}

final class MarketplaceProgram {
  const MarketplaceProgram({
    required this.id,
    required this.name_,
    required this.vendor,
    required this.terms,
    required this.accepted,
    required this.provider,
    required this.version,
    this.installed,
  });

  factory MarketplaceProgram.fromJson(Json json) => MarketplaceProgram(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    vendor: switch (json['vendor']) {
      final v? => v as String,
      _ => throw const FormatException('vendor'),
    },
    terms: switch (json['terms']) {
      final v? => v as String,
      _ => throw const FormatException('terms'),
    },
    accepted: switch (json['accepted']) {
      final v? => v as bool,
      _ => throw const FormatException('accepted'),
    },
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    installed: switch (json['installed']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String name_;
  final String vendor;
  final String terms;
  final bool accepted;
  final String provider;
  final String version;
  final String? installed;

  Json toJson() => {
    'id': id,
    'name': name_,
    'vendor': vendor,
    'terms': terms,
    'accepted': accepted,
    'provider': provider,
    'version': version,
    if (installed != null) 'installed': installed!,
  };
}

final class MarketplaceProgress {
  const MarketplaceProgress({
    required this.steps,
    this.received,
    this.total,
    this.problem,
  });

  factory MarketplaceProgress.fromJson(Json json) => MarketplaceProgress(
    steps: switch (json['steps']) {
      final v? => [
        for (final e in v as List) MarketplaceStep.fromJson(e as Json),
      ],
      _ => throw const FormatException('steps'),
    },
    received: switch (json['received']) {
      null => null,
      final v => (v as num).toInt(),
    },
    total: switch (json['total']) {
      null => null,
      final v => (v as num).toInt(),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => v as String,
    },
  );

  final List<MarketplaceStep> steps;
  final int? received;
  final int? total;
  final String? problem;

  Json toJson() => {
    'steps': [for (final e in steps) e.toJson()],
    if (received != null) 'received': received!,
    if (total != null) 'total': total!,
    if (problem != null) 'problem': problem!,
  };
}

final class MarketplaceRelease {
  const MarketplaceRelease({
    required this.source,
    required this.signer,
    required this.digest,
    required this.channel,
    required this.receipt,
  });

  factory MarketplaceRelease.fromJson(Json json) => MarketplaceRelease(
    source: switch (json['source']) {
      final v? => v as String,
      _ => throw const FormatException('source'),
    },
    signer: switch (json['signer']) {
      final v? => v as String,
      _ => throw const FormatException('signer'),
    },
    digest: switch (json['digest']) {
      final v? => v as String,
      _ => throw const FormatException('digest'),
    },
    channel: switch (json['channel']) {
      final v? => v as String,
      _ => throw const FormatException('channel'),
    },
    receipt: switch (json['receipt']) {
      final v? => v as String,
      _ => throw const FormatException('receipt'),
    },
  );

  final String source;
  final String signer;
  final String digest;
  final String channel;
  final String receipt;

  Json toJson() => {
    'source': source,
    'signer': signer,
    'digest': digest,
    'channel': channel,
    'receipt': receipt,
  };
}

enum MarketplaceState {
  get('GET'),
  installing('INSTALLING'),
  stopped('STOPPED'),
  installed('INSTALLED'),
  update('UPDATE'),
  needsApproval('NEEDS_APPROVAL'),
  needsSettings('NEEDS_SETTINGS'),
  off('OFF'),
  failed('FAILED'),
  blocked('BLOCKED'),
  unavailable('UNAVAILABLE');

  const MarketplaceState(this.wire);
  final String wire;

  static MarketplaceState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown MarketplaceState: $value'),
  );

  String toJson() => wire;
}

final class MarketplaceStep {
  const MarketplaceStep({required this.step, required this.state});

  factory MarketplaceStep.fromJson(Json json) => MarketplaceStep(
    step: switch (json['step']) {
      final v? => MarketplaceStepName.fromJson(v),
      _ => throw const FormatException('step'),
    },
    state: switch (json['state']) {
      final v? => MarketplaceStepState.fromJson(v),
      _ => throw const FormatException('state'),
    },
  );

  final MarketplaceStepName step;
  final MarketplaceStepState state;

  Json toJson() => {'step': step.toJson(), 'state': state.toJson()};
}

enum MarketplaceStepName {
  plugin('PLUGIN'),
  download('DOWNLOAD'),
  prepare('PREPARE'),
  check('CHECK'),
  signIn('SIGN_IN');

  const MarketplaceStepName(this.wire);
  final String wire;

  static MarketplaceStepName fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown MarketplaceStepName: $value'),
  );

  String toJson() => wire;
}

enum MarketplaceStepState {
  waiting('WAITING'),
  now('NOW'),
  done('DONE'),
  stopped('STOPPED');

  const MarketplaceStepState(this.wire);
  final String wire;

  static MarketplaceStepState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown MarketplaceStepState: $value'),
  );

  String toJson() => wire;
}

final class MarketplaceUnread {
  const MarketplaceUnread({
    required this.registry,
    required this.label,
    required this.problem,
  });

  factory MarketplaceUnread.fromJson(Json json) => MarketplaceUnread(
    registry: switch (json['registry']) {
      final v? => v as String,
      _ => throw const FormatException('registry'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    problem: switch (json['problem']) {
      final v? => v as String,
      _ => throw const FormatException('problem'),
    },
  );

  final String registry;
  final String label;
  final String problem;

  Json toJson() => {'registry': registry, 'label': label, 'problem': problem};
}

final class MatchBook {
  const MatchBook({
    required this.work,
    required this.title,
    required this.library,
    this.writers,
    this.recording,
  });

  factory MatchBook.fromJson(Json json) => MatchBook(
    work: switch (json['work']) {
      final v? => v as String,
      _ => throw const FormatException('work'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    library: switch (json['library']) {
      final v? => v as String,
      _ => throw const FormatException('library'),
    },
    writers: switch (json['writers']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    recording: switch (json['recording']) {
      null => null,
      final v => v as bool,
    },
  );

  final String work;
  final String title;
  final String library;
  final List<String>? writers;
  final bool? recording;

  Json toJson() => {
    'work': work,
    'title': title,
    'library': library,
    if (writers != null) 'writers': writers!,
    if (recording != null) 'recording': recording!,
  };
}

final class MetadataBatchList {
  const MetadataBatchList({required this.batches});

  factory MetadataBatchList.fromJson(Json json) => MetadataBatchList(
    batches: switch (json['batches']) {
      final v? => [
        for (final e in v as List) MetadataBatchStatus.fromJson(e as Json),
      ],
      _ => throw const FormatException('batches'),
    },
  );

  final List<MetadataBatchStatus> batches;

  Json toJson() => {
    'batches': [for (final e in batches) e.toJson()],
  };
}

final class MetadataBatchStatus {
  const MetadataBatchStatus({
    required this.id,
    required this.recipe,
    required this.language,
    required this.visibility,
    required this.providerProfile,
    this.scheduleId,
    required this.completed,
    required this.partial,
    required this.blocked,
    required this.pending,
    required this.failed,
    required this.cancelled,
    required this.jobs,
    required this.createdAt,
  });

  factory MetadataBatchStatus.fromJson(Json json) => MetadataBatchStatus(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    recipe: switch (json['recipe']) {
      final v? => v as String,
      _ => throw const FormatException('recipe'),
    },
    language: switch (json['language']) {
      final v? => v as String,
      _ => throw const FormatException('language'),
    },
    visibility: switch (json['visibility']) {
      final v? => v as Object,
      _ => throw const FormatException('visibility'),
    },
    providerProfile: switch (json['providerProfile']) {
      final v? => v as String,
      _ => throw const FormatException('providerProfile'),
    },
    scheduleId: switch (json['scheduleId']) {
      null => null,
      final v => v as String,
    },
    completed: switch (json['completed']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('completed'),
    },
    partial: switch (json['partial']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('partial'),
    },
    blocked: switch (json['blocked']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('blocked'),
    },
    pending: switch (json['pending']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('pending'),
    },
    failed: switch (json['failed']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('failed'),
    },
    cancelled: switch (json['cancelled']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('cancelled'),
    },
    jobs: switch (json['jobs']) {
      final v? => [
        for (final e in v as List) MetadataJobSummary.fromJson(e as Json),
      ],
      _ => throw const FormatException('jobs'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
  );

  final String id;
  final String recipe;
  final String language;
  final Object visibility;
  final String providerProfile;
  final String? scheduleId;
  final int completed;
  final int partial;
  final int blocked;
  final int pending;
  final int failed;
  final int cancelled;
  final List<MetadataJobSummary> jobs;
  final int createdAt;

  Json toJson() => {
    'id': id,
    'recipe': recipe,
    'language': language,
    'visibility': visibility,
    'providerProfile': providerProfile,
    if (scheduleId != null) 'scheduleId': scheduleId!,
    'completed': completed,
    'partial': partial,
    'blocked': blocked,
    'pending': pending,
    'failed': failed,
    'cancelled': cancelled,
    'jobs': [for (final e in jobs) e.toJson()],
    'createdAt': createdAt,
  };
}

final class MetadataExportRequest {
  const MetadataExportRequest({
    required this.editionId,
    this.mode,
    this.audience,
    this.revealSpoilers,
  });

  factory MetadataExportRequest.fromJson(Json json) => MetadataExportRequest(
    editionId: switch (json['editionId']) {
      final v? => v as String,
      _ => throw const FormatException('editionId'),
    },
    mode: switch (json['mode']) {
      null => null,
      final v => v as Object,
    },
    audience: switch (json['audience']) {
      null => null,
      final v => v as Object,
    },
    revealSpoilers: switch (json['revealSpoilers']) {
      null => null,
      final v => v as bool,
    },
  );

  final String editionId;
  final Object? mode;
  final Object? audience;
  final bool? revealSpoilers;

  Json toJson() => {
    'editionId': editionId,
    if (mode != null) 'mode': mode!,
    if (audience != null) 'audience': audience!,
    if (revealSpoilers != null) 'revealSpoilers': revealSpoilers!,
  };
}

final class MetadataImportSummary {
  const MetadataImportSummary({
    required this.dryRun,
    required this.bundleSha256,
    required this.create,
    required this.merge,
    required this.conflict,
    required this.protected,
    required this.skipped,
    required this.unbound,
    this.unboundId,
  });

  factory MetadataImportSummary.fromJson(Json json) => MetadataImportSummary(
    dryRun: switch (json['dryRun']) {
      final v? => v as bool,
      _ => throw const FormatException('dryRun'),
    },
    bundleSha256: switch (json['bundleSha256']) {
      final v? => v as String,
      _ => throw const FormatException('bundleSha256'),
    },
    create: switch (json['create']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('create'),
    },
    merge: switch (json['merge']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('merge'),
    },
    conflict: switch (json['conflict']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('conflict'),
    },
    protected: switch (json['protected']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('protected'),
    },
    skipped: switch (json['skipped']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('skipped'),
    },
    unbound: switch (json['unbound']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('unbound'),
    },
    unboundId: switch (json['unboundId']) {
      null => null,
      final v => v as String,
    },
  );

  final bool dryRun;
  final String bundleSha256;
  final int create;
  final int merge;
  final int conflict;
  final int protected;
  final int skipped;
  final int unbound;
  final String? unboundId;

  Json toJson() => {
    'dryRun': dryRun,
    'bundleSha256': bundleSha256,
    'create': create,
    'merge': merge,
    'conflict': conflict,
    'protected': protected,
    'skipped': skipped,
    'unbound': unbound,
    if (unboundId != null) 'unboundId': unboundId!,
  };
}

final class MetadataJobSummary {
  const MetadataJobSummary({
    required this.id,
    required this.batchId,
    required this.seriesId,
    this.editionId,
    this.pinnedSourceSha256,
    required this.recipe,
    required this.language,
    required this.visibility,
    required this.providerProfile,
    required this.state,
    required this.attempt,
    required this.completedStages,
    required this.totalStages,
    this.reason,
    required this.createdAt,
    required this.updatedAt,
  });

  factory MetadataJobSummary.fromJson(Json json) => MetadataJobSummary(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    batchId: switch (json['batchId']) {
      final v? => v as String,
      _ => throw const FormatException('batchId'),
    },
    seriesId: switch (json['seriesId']) {
      final v? => v as String,
      _ => throw const FormatException('seriesId'),
    },
    editionId: switch (json['editionId']) {
      null => null,
      final v => v as String,
    },
    pinnedSourceSha256: switch (json['pinnedSourceSha256']) {
      null => null,
      final v => v as String,
    },
    recipe: switch (json['recipe']) {
      final v? => v as String,
      _ => throw const FormatException('recipe'),
    },
    language: switch (json['language']) {
      final v? => v as String,
      _ => throw const FormatException('language'),
    },
    visibility: switch (json['visibility']) {
      final v? => v as Object,
      _ => throw const FormatException('visibility'),
    },
    providerProfile: switch (json['providerProfile']) {
      final v? => v as String,
      _ => throw const FormatException('providerProfile'),
    },
    state: switch (json['state']) {
      final v? => v as Object,
      _ => throw const FormatException('state'),
    },
    attempt: switch (json['attempt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('attempt'),
    },
    completedStages: switch (json['completedStages']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('completedStages'),
    },
    totalStages: switch (json['totalStages']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('totalStages'),
    },
    reason: switch (json['reason']) {
      null => null,
      final v => v as String,
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
  );

  final String id;
  final String batchId;
  final String seriesId;
  final String? editionId;
  final String? pinnedSourceSha256;
  final String recipe;
  final String language;
  final Object visibility;
  final String providerProfile;
  final Object state;
  final int attempt;
  final int completedStages;
  final int totalStages;
  final String? reason;
  final int createdAt;
  final int updatedAt;

  Json toJson() => {
    'id': id,
    'batchId': batchId,
    'seriesId': seriesId,
    if (editionId != null) 'editionId': editionId!,
    if (pinnedSourceSha256 != null) 'pinnedSourceSha256': pinnedSourceSha256!,
    'recipe': recipe,
    'language': language,
    'visibility': visibility,
    'providerProfile': providerProfile,
    'state': state,
    'attempt': attempt,
    'completedStages': completedStages,
    'totalStages': totalStages,
    if (reason != null) 'reason': reason!,
    'createdAt': createdAt,
    'updatedAt': updatedAt,
  };
}

final class MetadataScheduleView {
  const MetadataScheduleView({
    required this.id,
    required this.etag,
    required this.rule,
    required this.localTime,
    this.dayOfWeek,
    required this.zoneId,
    required this.recipe,
    required this.language,
    required this.visibility,
    required this.providerProfile,
    required this.paused,
    this.nextRunUtc,
    this.nextRunLocal,
    required this.skippedMissedCount,
    required this.items,
    required this.createdAt,
    required this.updatedAt,
  });

  factory MetadataScheduleView.fromJson(Json json) => MetadataScheduleView(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    etag: switch (json['etag']) {
      final v? => v as String,
      _ => throw const FormatException('etag'),
    },
    rule: switch (json['rule']) {
      final v? => v as Object,
      _ => throw const FormatException('rule'),
    },
    localTime: switch (json['localTime']) {
      final v? => v as String,
      _ => throw const FormatException('localTime'),
    },
    dayOfWeek: switch (json['dayOfWeek']) {
      null => null,
      final v => (v as num).toInt(),
    },
    zoneId: switch (json['zoneId']) {
      final v? => v as String,
      _ => throw const FormatException('zoneId'),
    },
    recipe: switch (json['recipe']) {
      final v? => v as String,
      _ => throw const FormatException('recipe'),
    },
    language: switch (json['language']) {
      final v? => v as String,
      _ => throw const FormatException('language'),
    },
    visibility: switch (json['visibility']) {
      final v? => v as Object,
      _ => throw const FormatException('visibility'),
    },
    providerProfile: switch (json['providerProfile']) {
      final v? => v as String,
      _ => throw const FormatException('providerProfile'),
    },
    paused: switch (json['paused']) {
      final v? => v as bool,
      _ => throw const FormatException('paused'),
    },
    nextRunUtc: switch (json['nextRunUtc']) {
      null => null,
      final v => (v as num).toInt(),
    },
    nextRunLocal: switch (json['nextRunLocal']) {
      null => null,
      final v => v as String,
    },
    skippedMissedCount: switch (json['skippedMissedCount']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('skippedMissedCount'),
    },
    items: switch (json['items']) {
      final v? => [
        for (final e in v as List) MetadataSelectionItem.fromJson(e as Json),
      ],
      _ => throw const FormatException('items'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
  );

  final String id;
  final String etag;
  final Object rule;
  final String localTime;
  final int? dayOfWeek;
  final String zoneId;
  final String recipe;
  final String language;
  final Object visibility;
  final String providerProfile;
  final bool paused;
  final int? nextRunUtc;
  final String? nextRunLocal;
  final int skippedMissedCount;
  final List<MetadataSelectionItem> items;
  final int createdAt;
  final int updatedAt;

  Json toJson() => {
    'id': id,
    'etag': etag,
    'rule': rule,
    'localTime': localTime,
    if (dayOfWeek != null) 'dayOfWeek': dayOfWeek!,
    'zoneId': zoneId,
    'recipe': recipe,
    'language': language,
    'visibility': visibility,
    'providerProfile': providerProfile,
    'paused': paused,
    if (nextRunUtc != null) 'nextRunUtc': nextRunUtc!,
    if (nextRunLocal != null) 'nextRunLocal': nextRunLocal!,
    'skippedMissedCount': skippedMissedCount,
    'items': [for (final e in items) e.toJson()],
    'createdAt': createdAt,
    'updatedAt': updatedAt,
  };
}

final class MetadataSelectionItem {
  const MetadataSelectionItem({
    required this.seriesId,
    this.editionId,
    this.pinnedSourceSha256,
  });

  factory MetadataSelectionItem.fromJson(Json json) => MetadataSelectionItem(
    seriesId: switch (json['seriesId']) {
      final v? => v as String,
      _ => throw const FormatException('seriesId'),
    },
    editionId: switch (json['editionId']) {
      null => null,
      final v => v as String,
    },
    pinnedSourceSha256: switch (json['pinnedSourceSha256']) {
      null => null,
      final v => v as String,
    },
  );

  final String seriesId;
  final String? editionId;
  final String? pinnedSourceSha256;

  Json toJson() => {
    'seriesId': seriesId,
    if (editionId != null) 'editionId': editionId!,
    if (pinnedSourceSha256 != null) 'pinnedSourceSha256': pinnedSourceSha256!,
  };
}

final class ModelOption {
  const ModelOption({
    required this.id,
    required this.label,
    required this.service,
    required this.destination,
    required this.tasks,
    this.status,
    this.billing,
  });

  factory ModelOption.fromJson(Json json) => ModelOption(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    service: switch (json['service']) {
      final v? => v as String,
      _ => throw const FormatException('service'),
    },
    destination: switch (json['destination']) {
      final v? => v as String,
      _ => throw const FormatException('destination'),
    },
    tasks: switch (json['tasks']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('tasks'),
    },
    status: switch (json['status']) {
      null => null,
      final v => v as String,
    },
    billing: switch (json['billing']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String label;
  final String service;
  final String destination;
  final List<String> tasks;
  final String? status;
  final String? billing;

  Json toJson() => {
    'id': id,
    'label': label,
    'service': service,
    'destination': destination,
    'tasks': tasks,
    if (status != null) 'status': status!,
    if (billing != null) 'billing': billing!,
  };
}

enum ModelReceiptCharge {
  none('none'),
  allowance('allowance'),
  estimate('estimate'),
  confirmed('confirmed'),
  unknown('unknown');

  const ModelReceiptCharge(this.wire);
  final String wire;

  static ModelReceiptCharge fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ModelReceiptCharge: $value'),
  );

  String toJson() => wire;
}

enum ModelReceiptResolution {
  notCharged('not_charged');

  const ModelReceiptResolution(this.wire);
  final String wire;

  static ModelReceiptResolution fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown ModelReceiptResolution: $value'),
  );

  String toJson() => wire;
}

final class ModelReceipt {
  const ModelReceipt({
    required this.id,
    required this.task,
    required this.model,
    required this.destination,
    required this.state,
    required this.time,
    this.provider,
    this.charge,
    this.inputTokens,
    this.outputTokens,
    this.cost,
    this.currency,
    this.requestedModel,
    this.resolution,
    this.compares,
  });

  factory ModelReceipt.fromJson(Json json) => ModelReceipt(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    task: switch (json['task']) {
      final v? => v as String,
      _ => throw const FormatException('task'),
    },
    model: switch (json['model']) {
      final v? => v as String,
      _ => throw const FormatException('model'),
    },
    destination: switch (json['destination']) {
      final v? => v as String,
      _ => throw const FormatException('destination'),
    },
    state: switch (json['state']) {
      final v? => v as String,
      _ => throw const FormatException('state'),
    },
    time: switch (json['time']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('time'),
    },
    provider: switch (json['provider']) {
      null => null,
      final v => v as String,
    },
    charge: switch (json['charge']) {
      null => null,
      final v => ModelReceiptCharge.fromJson(v),
    },
    inputTokens: switch (json['inputTokens']) {
      null => null,
      final v => (v as num).toInt(),
    },
    outputTokens: switch (json['outputTokens']) {
      null => null,
      final v => (v as num).toInt(),
    },
    cost: switch (json['cost']) {
      null => null,
      final v => (v as num).toInt(),
    },
    currency: switch (json['currency']) {
      null => null,
      final v => v as String,
    },
    requestedModel: switch (json['requestedModel']) {
      null => null,
      final v => v as String,
    },
    resolution: switch (json['resolution']) {
      null => null,
      final v => ModelReceiptResolution.fromJson(v),
    },
    compares: switch (json['compares']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String task;
  final String model;
  final String destination;
  final String state;
  final int time;
  final String? provider;
  final ModelReceiptCharge? charge;
  final int? inputTokens;
  final int? outputTokens;
  final int? cost;
  final String? currency;
  final String? requestedModel;
  final ModelReceiptResolution? resolution;
  final String? compares;

  Json toJson() => {
    'id': id,
    'task': task,
    'model': model,
    'destination': destination,
    'state': state,
    'time': time,
    if (provider != null) 'provider': provider!,
    if (charge != null) 'charge': charge!.toJson(),
    if (inputTokens != null) 'inputTokens': inputTokens!,
    if (outputTokens != null) 'outputTokens': outputTokens!,
    if (cost != null) 'cost': cost!,
    if (currency != null) 'currency': currency!,
    if (requestedModel != null) 'requestedModel': requestedModel!,
    if (resolution != null) 'resolution': resolution!.toJson(),
    if (compares != null) 'compares': compares!,
  };
}

final class ModelReview {
  const ModelReview({
    required this.modelId,
    required this.task,
    required this.pack,
    required this.cohort,
    required this.useful,
    required this.answerable,
    required this.abstained,
    required this.coldP95Ms,
    required this.warmP95Ms,
  });

  factory ModelReview.fromJson(Json json) => ModelReview(
    modelId: switch (json['modelId']) {
      final v? => v as String,
      _ => throw const FormatException('modelId'),
    },
    task: switch (json['task']) {
      final v? => v as String,
      _ => throw const FormatException('task'),
    },
    pack: switch (json['pack']) {
      final v? => v as String,
      _ => throw const FormatException('pack'),
    },
    cohort: switch (json['cohort']) {
      final v? => v as String,
      _ => throw const FormatException('cohort'),
    },
    useful: switch (json['useful']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('useful'),
    },
    answerable: switch (json['answerable']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('answerable'),
    },
    abstained: switch (json['abstained']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('abstained'),
    },
    coldP95Ms: switch (json['coldP95Ms']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('coldP95Ms'),
    },
    warmP95Ms: switch (json['warmP95Ms']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('warmP95Ms'),
    },
  );

  final String modelId;
  final String task;
  final String pack;
  final String cohort;
  final int useful;
  final int answerable;
  final int abstained;
  final int coldP95Ms;
  final int warmP95Ms;

  Json toJson() => {
    'modelId': modelId,
    'task': task,
    'pack': pack,
    'cohort': cohort,
    'useful': useful,
    'answerable': answerable,
    'abstained': abstained,
    'coldP95Ms': coldP95Ms,
    'warmP95Ms': warmP95Ms,
  };
}

enum MusicAction {
  play('play'),
  pause('pause'),
  next('next'),
  previous('previous'),
  seek('seek'),
  volume('volume'),
  repeat('repeat'),
  shuffle('shuffle');

  const MusicAction(this.wire);
  final String wire;

  static MusicAction fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown MusicAction: $value'),
  );

  String toJson() => wire;
}

final class MusicCapabilities {
  const MusicCapabilities({
    required this.streams,
    required this.controls,
    required this.lists,
    required this.searches,
    required this.artwork,
    required this.metadata,
    required this.destinations,
    required this.actions,
  });

  factory MusicCapabilities.fromJson(Json json) => MusicCapabilities(
    streams: switch (json['streams']) {
      final v? => v as bool,
      _ => throw const FormatException('streams'),
    },
    controls: switch (json['controls']) {
      final v? => v as bool,
      _ => throw const FormatException('controls'),
    },
    lists: switch (json['lists']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('lists'),
    },
    searches: switch (json['searches']) {
      final v? => v as bool,
      _ => throw const FormatException('searches'),
    },
    artwork: switch (json['artwork']) {
      final v? => v as bool,
      _ => throw const FormatException('artwork'),
    },
    metadata: switch (json['metadata']) {
      final v? => v as bool,
      _ => throw const FormatException('metadata'),
    },
    destinations: switch (json['destinations']) {
      final v? => v as bool,
      _ => throw const FormatException('destinations'),
    },
    actions: switch (json['actions']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('actions'),
    },
  );

  final bool streams;
  final bool controls;
  final List<String> lists;
  final bool searches;
  final bool artwork;
  final bool metadata;
  final bool destinations;
  final List<String> actions;

  Json toJson() => {
    'streams': streams,
    'controls': controls,
    'lists': lists,
    'searches': searches,
    'artwork': artwork,
    'metadata': metadata,
    'destinations': destinations,
    'actions': actions,
  };
}

final class MusicChapterChange {
  const MusicChapterChange({
    required this.edition,
    required this.from,
    required this.to,
  });

  factory MusicChapterChange.fromJson(Json json) => MusicChapterChange(
    edition: switch (json['edition']) {
      final v? => v as String,
      _ => throw const FormatException('edition'),
    },
    from: switch (json['from']) {
      final v? => v as String,
      _ => throw const FormatException('from'),
    },
    to: switch (json['to']) {
      final v? => v as String,
      _ => throw const FormatException('to'),
    },
  );

  final String edition;
  final String from;
  final String to;

  Json toJson() => {'edition': edition, 'from': from, 'to': to};
}

final class MusicChoice {
  const MusicChoice({
    required this.kind,
    this.source,
    this.item,
    this.title,
    required this.available,
  });

  factory MusicChoice.fromJson(Json json) => MusicChoice(
    kind: switch (json['kind']) {
      final v? => MusicChoiceKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    source: switch (json['source']) {
      null => null,
      final v => v as String,
    },
    item: switch (json['item']) {
      null => null,
      final v => v as String,
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    available: switch (json['available']) {
      final v? => v as bool,
      _ => throw const FormatException('available'),
    },
  );

  final MusicChoiceKind kind;
  final String? source;
  final String? item;
  final String? title;
  final bool available;

  Json toJson() => {
    'kind': kind.toJson(),
    if (source != null) 'source': source!,
    if (item != null) 'item': item!,
    if (title != null) 'title': title!,
    'available': available,
  };
}

enum MusicChoiceKind {
  album('album'),
  playlist('playlist'),
  track('track'),
  none('none');

  const MusicChoiceKind(this.wire);
  final String wire;

  static MusicChoiceKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown MusicChoiceKind: $value'),
  );

  String toJson() => wire;
}

final class MusicCommand {
  const MusicCommand({
    required this.action,
    this.item,
    this.seconds,
    this.volume,
    this.repeat,
    this.shuffle,
  });

  factory MusicCommand.fromJson(Json json) => MusicCommand(
    action: switch (json['action']) {
      final v? => MusicAction.fromJson(v),
      _ => throw const FormatException('action'),
    },
    item: switch (json['item']) {
      null => null,
      final v => v as String,
    },
    seconds: switch (json['seconds']) {
      null => null,
      final v => (v as num).toInt(),
    },
    volume: switch (json['volume']) {
      null => null,
      final v => (v as num).toInt(),
    },
    repeat: switch (json['repeat']) {
      null => null,
      final v => MusicRepeat.fromJson(v),
    },
    shuffle: switch (json['shuffle']) {
      null => null,
      final v => v as bool,
    },
  );

  final MusicAction action;
  final String? item;
  final int? seconds;
  final int? volume;
  final MusicRepeat? repeat;
  final bool? shuffle;

  Json toJson() => {
    'action': action.toJson(),
    if (item != null) 'item': item!,
    if (seconds != null) 'seconds': seconds!,
    if (volume != null) 'volume': volume!,
    if (repeat != null) 'repeat': repeat!.toJson(),
    if (shuffle != null) 'shuffle': shuffle!,
  };
}

final class MusicDestination {
  const MusicDestination({
    required this.id,
    required this.name_,
    required this.chosen,
    required this.busy,
  });

  factory MusicDestination.fromJson(Json json) => MusicDestination(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    chosen: switch (json['chosen']) {
      final v? => v as bool,
      _ => throw const FormatException('chosen'),
    },
    busy: switch (json['busy']) {
      final v? => v as bool,
      _ => throw const FormatException('busy'),
    },
  );

  final String id;
  final String name_;
  final bool chosen;
  final bool busy;

  Json toJson() => {'id': id, 'name': name_, 'chosen': chosen, 'busy': busy};
}

final class MusicDestinationChoice {
  const MusicDestinationChoice({required this.destination});

  factory MusicDestinationChoice.fromJson(Json json) => MusicDestinationChoice(
    destination: switch (json['destination']) {
      final v? => v as String,
      _ => throw const FormatException('destination'),
    },
  );

  final String destination;

  Json toJson() => {'destination': destination};
}

final class MusicDestinations {
  const MusicDestinations({required this.destinations, this.lost});

  factory MusicDestinations.fromJson(Json json) => MusicDestinations(
    destinations: switch (json['destinations']) {
      final v? => [
        for (final e in v as List) MusicDestination.fromJson(e as Json),
      ],
      _ => throw const FormatException('destinations'),
    },
    lost: switch (json['lost']) {
      null => null,
      final v => v as String,
    },
  );

  final List<MusicDestination> destinations;
  final String? lost;

  Json toJson() => {
    'destinations': [for (final e in destinations) e.toJson()],
    if (lost != null) 'lost': lost!,
  };
}

final class MusicDetails {
  const MusicDetails({
    this.artist,
    this.album,
    this.track,
    this.disc,
    this.seconds,
    this.year,
    this.genre,
  });

  factory MusicDetails.fromJson(Json json) => MusicDetails(
    artist: switch (json['artist']) {
      null => null,
      final v => v as String,
    },
    album: switch (json['album']) {
      null => null,
      final v => v as String,
    },
    track: switch (json['track']) {
      null => null,
      final v => (v as num).toInt(),
    },
    disc: switch (json['disc']) {
      null => null,
      final v => (v as num).toInt(),
    },
    seconds: switch (json['seconds']) {
      null => null,
      final v => (v as num).toInt(),
    },
    year: switch (json['year']) {
      null => null,
      final v => (v as num).toInt(),
    },
    genre: switch (json['genre']) {
      null => null,
      final v => v as String,
    },
  );

  final String? artist;
  final String? album;
  final int? track;
  final int? disc;
  final int? seconds;
  final int? year;
  final String? genre;

  Json toJson() => {
    if (artist != null) 'artist': artist!,
    if (album != null) 'album': album!,
    if (track != null) 'track': track!,
    if (disc != null) 'disc': disc!,
    if (seconds != null) 'seconds': seconds!,
    if (year != null) 'year': year!,
    if (genre != null) 'genre': genre!,
  };
}

final class MusicFollowed {
  const MusicFollowed({
    this.music,
    required this.changed,
    required this.started,
  });

  factory MusicFollowed.fromJson(Json json) => MusicFollowed(
    music: switch (json['music']) {
      null => null,
      final v => MusicChoice.fromJson(v as Json),
    },
    changed: switch (json['changed']) {
      final v? => v as bool,
      _ => throw const FormatException('changed'),
    },
    started: switch (json['started']) {
      final v? => v as bool,
      _ => throw const FormatException('started'),
    },
  );

  final MusicChoice? music;
  final bool changed;
  final bool started;

  Json toJson() => {
    if (music != null) 'music': music!.toJson(),
    'changed': changed,
    'started': started,
  };
}

final class MusicItem {
  const MusicItem({
    required this.id,
    required this.kind,
    required this.title,
    this.details,
  });

  factory MusicItem.fromJson(Json json) => MusicItem(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => MusicItemKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    details: switch (json['details']) {
      null => null,
      final v => MusicDetails.fromJson(v as Json),
    },
  );

  final String id;
  final MusicItemKind kind;
  final String title;
  final MusicDetails? details;

  Json toJson() => {
    'id': id,
    'kind': kind.toJson(),
    'title': title,
    if (details != null) 'details': details!.toJson(),
  };
}

enum MusicItemKind {
  album('album'),
  playlist('playlist'),
  track('track');

  const MusicItemKind(this.wire);
  final String wire;

  static MusicItemKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown MusicItemKind: $value'),
  );

  String toJson() => wire;
}

final class MusicPage {
  const MusicPage({required this.items, this.next});

  factory MusicPage.fromJson(Json json) => MusicPage(
    items: switch (json['items']) {
      final v? => [for (final e in v as List) MusicItem.fromJson(e as Json)],
      _ => throw const FormatException('items'),
    },
    next: switch (json['next']) {
      null => null,
      final v => v as String,
    },
  );

  final List<MusicItem> items;
  final String? next;

  Json toJson() => {
    'items': [for (final e in items) e.toJson()],
    if (next != null) 'next': next!,
  };
}

final class MusicPlaying {
  const MusicPlaying({
    required this.playing,
    this.item,
    this.track,
    this.positionSeconds,
    this.volume,
    this.repeat,
    this.shuffle,
  });

  factory MusicPlaying.fromJson(Json json) => MusicPlaying(
    playing: switch (json['playing']) {
      final v? => v as bool,
      _ => throw const FormatException('playing'),
    },
    item: switch (json['item']) {
      null => null,
      final v => MusicItem.fromJson(v as Json),
    },
    track: switch (json['track']) {
      null => null,
      final v => MusicItem.fromJson(v as Json),
    },
    positionSeconds: switch (json['positionSeconds']) {
      null => null,
      final v => (v as num).toInt(),
    },
    volume: switch (json['volume']) {
      null => null,
      final v => (v as num).toInt(),
    },
    repeat: switch (json['repeat']) {
      null => null,
      final v => MusicRepeat.fromJson(v),
    },
    shuffle: switch (json['shuffle']) {
      null => null,
      final v => v as bool,
    },
  );

  final bool playing;
  final MusicItem? item;
  final MusicItem? track;
  final int? positionSeconds;
  final int? volume;
  final MusicRepeat? repeat;
  final bool? shuffle;

  Json toJson() => {
    'playing': playing,
    if (item != null) 'item': item!.toJson(),
    if (track != null) 'track': track!.toJson(),
    if (positionSeconds != null) 'positionSeconds': positionSeconds!,
    if (volume != null) 'volume': volume!,
    if (repeat != null) 'repeat': repeat!.toJson(),
    if (shuffle != null) 'shuffle': shuffle!,
  };
}

final class MusicReaders {
  const MusicReaders({required this.readers});

  factory MusicReaders.fromJson(Json json) => MusicReaders(
    readers: switch (json['readers']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('readers'),
    },
  );

  final List<String> readers;

  Json toJson() => {'readers': readers};
}

enum MusicRepeat {
  off('off'),
  all('all'),
  one('one');

  const MusicRepeat(this.wire);
  final String wire;

  static MusicRepeat fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown MusicRepeat: $value'),
  );

  String toJson() => wire;
}

final class MusicSource {
  const MusicSource({
    required this.id,
    required this.name_,
    required this.destination,
    this.kept,
    required this.paidBy,
    required this.can,
  });

  factory MusicSource.fromJson(Json json) => MusicSource(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    destination: switch (json['destination']) {
      final v? => v as String,
      _ => throw const FormatException('destination'),
    },
    kept: switch (json['kept']) {
      null => null,
      final v => v as String,
    },
    paidBy: switch (json['paidBy']) {
      final v? => PluginPayer.fromJson(v),
      _ => throw const FormatException('paidBy'),
    },
    can: switch (json['can']) {
      final v? => MusicCapabilities.fromJson(v as Json),
      _ => throw const FormatException('can'),
    },
  );

  final String id;
  final String name_;
  final String destination;
  final String? kept;
  final PluginPayer paidBy;
  final MusicCapabilities can;

  Json toJson() => {
    'id': id,
    'name': name_,
    'destination': destination,
    if (kept != null) 'kept': kept!,
    'paidBy': paidBy.toJson(),
    'can': can.toJson(),
  };
}

final class MusicSources {
  const MusicSources({required this.sources});

  factory MusicSources.fromJson(Json json) => MusicSources(
    sources: switch (json['sources']) {
      final v? => [for (final e in v as List) MusicSource.fromJson(e as Json)],
      _ => throw const FormatException('sources'),
    },
  );

  final List<MusicSource> sources;

  Json toJson() => {
    'sources': [for (final e in sources) e.toJson()],
  };
}

final class NewAiThread {
  const NewAiThread({required this.mode, this.book, this.title, this.choice});

  factory NewAiThread.fromJson(Json json) => NewAiThread(
    mode: switch (json['mode']) {
      final v? => v as String,
      _ => throw const FormatException('mode'),
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    choice: switch (json['choice']) {
      null => null,
      final v => AiModelChoice.fromJson(v as Json),
    },
  );

  final String mode;
  final String? book;
  final String? title;
  final AiModelChoice? choice;

  Json toJson() => {
    'mode': mode,
    if (book != null) 'book': book!,
    if (title != null) 'title': title!,
    if (choice != null) 'choice': choice!.toJson(),
  };
}

final class NewLibrary {
  const NewLibrary({
    required this.provider,
    required this.name_,
    required this.location,
    this.credential,
    this.readerAccounts = false,
  });

  factory NewLibrary.fromJson(Json json) => NewLibrary(
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    location: switch (json['location']) {
      final v? => v as String,
      _ => throw const FormatException('location'),
    },
    credential: switch (json['credential']) {
      null => null,
      final v => v as String,
    },
    readerAccounts: switch (json['readerAccounts']) {
      null => false,
      final v => v as bool,
    },
  );

  final String provider;
  final String name_;
  final String location;
  final String? credential;
  final bool readerAccounts;

  Json toJson() => {
    'provider': provider,
    'name': name_,
    'location': location,
    if (credential != null) 'credential': credential!,
    'readerAccounts': readerAccounts,
  };
}

final class NewPasswordRequest {
  const NewPasswordRequest({
    required this.newPassword,
    this.password,
    this.deviceSecret,
  });

  factory NewPasswordRequest.fromJson(Json json) => NewPasswordRequest(
    newPassword: switch (json['newPassword']) {
      final v? => v as String,
      _ => throw const FormatException('newPassword'),
    },
    password: switch (json['password']) {
      null => null,
      final v => v as String,
    },
    deviceSecret: switch (json['deviceSecret']) {
      null => null,
      final v => v as String,
    },
  );

  final String newPassword;
  final String? password;
  final String? deviceSecret;

  Json toJson() => {
    'newPassword': newPassword,
    if (password != null) 'password': password!,
    if (deviceSecret != null) 'deviceSecret': deviceSecret!,
  };
}

final class NewerNoteRule {
  const NewerNoteRule({required this.rule, required this.words, this.onlyIn});

  factory NewerNoteRule.fromJson(Json json) => NewerNoteRule(
    rule: switch (json['rule']) {
      final v? => v as String,
      _ => throw const FormatException('rule'),
    },
    words: switch (json['words']) {
      final v? => v as String,
      _ => throw const FormatException('words'),
    },
    onlyIn: switch (json['onlyIn']) {
      null => null,
      final v => v as String,
    },
  );

  final String rule;
  final String words;
  final String? onlyIn;

  Json toJson() => {
    'rule': rule,
    'words': words,
    if (onlyIn != null) 'onlyIn': onlyIn!,
  };
}

final class NextIssue {
  const NextIssue({required this.book, this.skipped});

  factory NextIssue.fromJson(Json json) => NextIssue(
    book: switch (json['book']) {
      null => null,
      final v => ShelfBook.fromJson(v as Json),
    },
    skipped: switch (json['skipped']) {
      null => null,
      final v => [for (final e in v as List) (e as num).toInt()],
    },
  );

  final ShelfBook? book;
  final List<int>? skipped;

  Json toJson() => {
    'book': book == null ? null : book!.toJson(),
    if (skipped != null) 'skipped': skipped!,
  };
}

enum NoteAuthor {
  reader('reader'),
  agent('agent');

  const NoteAuthor(this.wire);
  final String wire;

  static NoteAuthor fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown NoteAuthor: $value'),
  );

  String toJson() => wire;
}

final class NoteBlock {
  const NoteBlock({
    required this.id,
    required this.kind,
    required this.text,
    this.depth,
    this.fields,
    this.spans,
    this.sources,
    required this.author,
    required this.revision,
  });

  factory NoteBlock.fromJson(Json json) => NoteBlock(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    depth: switch (json['depth']) {
      null => null,
      final v => (v as num).toInt(),
    },
    fields: switch (json['fields']) {
      null => null,
      final v => {
        for (final e in (v as Map).entries) e.key as String: e.value as Object,
      },
    },
    spans: switch (json['spans']) {
      null => null,
      final v => [for (final e in v as List) NoteSpan.fromJson(e as Json)],
    },
    sources: switch (json['sources']) {
      null => null,
      final v => [for (final e in v as List) NoteSource.fromJson(e as Json)],
    },
    author: switch (json['author']) {
      final v? => NoteAuthor.fromJson(v),
      _ => throw const FormatException('author'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
  );

  final String id;
  final String kind;
  final String text;
  final int? depth;
  final Map<String, Object>? fields;
  final List<NoteSpan>? spans;
  final List<NoteSource>? sources;
  final NoteAuthor author;
  final int revision;

  Json toJson() => {
    'id': id,
    'kind': kind,
    'text': text,
    if (depth != null) 'depth': depth!,
    if (fields != null) 'fields': fields!,
    if (spans != null) 'spans': [for (final e in spans!) e.toJson()],
    if (sources != null) 'sources': [for (final e in sources!) e.toJson()],
    'author': author.toJson(),
    'revision': revision,
  };
}

final class NoteBlockChapter {
  const NoteBlockChapter({required this.block, required this.title});

  factory NoteBlockChapter.fromJson(Json json) => NoteBlockChapter(
    block: switch (json['block']) {
      final v? => v as String,
      _ => throw const FormatException('block'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
  );

  final String block;
  final String title;

  Json toJson() => {'block': block, 'title': title};
}

final class NoteBlockInput {
  const NoteBlockInput({
    this.id,
    required this.kind,
    this.text = '',
    this.depth,
    this.fields,
    this.spans,
    this.sources,
  });

  factory NoteBlockInput.fromJson(Json json) => NoteBlockInput(
    id: switch (json['id']) {
      null => null,
      final v => v as String,
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    text: switch (json['text']) {
      null => '',
      final v => v as String,
    },
    depth: switch (json['depth']) {
      null => null,
      final v => (v as num).toInt(),
    },
    fields: switch (json['fields']) {
      null => null,
      final v => {
        for (final e in (v as Map).entries) e.key as String: e.value as Object,
      },
    },
    spans: switch (json['spans']) {
      null => null,
      final v => [for (final e in v as List) NoteSpan.fromJson(e as Json)],
    },
    sources: switch (json['sources']) {
      null => null,
      final v => [for (final e in v as List) NoteSource.fromJson(e as Json)],
    },
  );

  final String? id;
  final String kind;
  final String text;
  final int? depth;
  final Map<String, Object>? fields;
  final List<NoteSpan>? spans;
  final List<NoteSource>? sources;

  Json toJson() => {
    if (id != null) 'id': id!,
    'kind': kind,
    'text': text,
    if (depth != null) 'depth': depth!,
    if (fields != null) 'fields': fields!,
    if (spans != null) 'spans': [for (final e in spans!) e.toJson()],
    if (sources != null) 'sources': [for (final e in sources!) e.toJson()],
  };
}

final class NoteChangeBlock extends NoteOperation {
  const NoteChangeBlock({
    required this.block,
    this.kind,
    this.text,
    this.depth,
    this.fields,
    this.spans,
    this.sources,
  });

  factory NoteChangeBlock.fromJson(Json json) => json['type'] != 'change'
      ? throw const FormatException('type')
      : NoteChangeBlock(
          block: switch (json['block']) {
            final v? => v as String,
            _ => throw const FormatException('block'),
          },
          kind: switch (json['kind']) {
            null => null,
            final v => v as String,
          },
          text: switch (json['text']) {
            null => null,
            final v => v as String,
          },
          depth: switch (json['depth']) {
            null => null,
            final v => (v as num).toInt(),
          },
          fields: switch (json['fields']) {
            null => null,
            final v => {
              for (final e in (v as Map).entries)
                e.key as String: e.value as Object,
            },
          },
          spans: switch (json['spans']) {
            null => null,
            final v => [
              for (final e in v as List) NoteSpan.fromJson(e as Json),
            ],
          },
          sources: switch (json['sources']) {
            null => null,
            final v => [
              for (final e in v as List) NoteSource.fromJson(e as Json),
            ],
          },
        );

  final String block;
  final String? kind;
  final String? text;
  final int? depth;
  final Map<String, Object>? fields;
  final List<NoteSpan>? spans;
  final List<NoteSource>? sources;

  @override
  Json toJson() => {
    'type': 'change',
    'block': block,
    if (kind != null) 'kind': kind!,
    if (text != null) 'text': text!,
    if (depth != null) 'depth': depth!,
    if (fields != null) 'fields': fields!,
    if (spans != null) 'spans': [for (final e in spans!) e.toJson()],
    if (sources != null) 'sources': [for (final e in sources!) e.toJson()],
  };
}

final class NoteDraft {
  const NoteDraft({
    required this.id,
    required this.bookId,
    required this.href,
    required this.start,
    required this.end,
    required this.quote,
    required this.body,
    this.chapter,
    this.fromDevice,
    required this.createdAt,
  });

  factory NoteDraft.fromJson(Json json) => NoteDraft(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    bookId: switch (json['bookId']) {
      final v? => v as String,
      _ => throw const FormatException('bookId'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    fromDevice: switch (json['fromDevice']) {
      null => null,
      final v => v as String,
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
  );

  final String id;
  final String bookId;
  final String href;
  final int start;
  final int end;
  final String quote;
  final String body;
  final int? chapter;
  final String? fromDevice;
  final int createdAt;

  Json toJson() => {
    'id': id,
    'bookId': bookId,
    'href': href,
    'start': start,
    'end': end,
    'quote': quote,
    'body': body,
    if (chapter != null) 'chapter': chapter!,
    if (fromDevice != null) 'fromDevice': fromDevice!,
    'createdAt': createdAt,
  };
}

final class NoteDrafts {
  const NoteDrafts({required this.drafts});

  factory NoteDrafts.fromJson(Json json) => NoteDrafts(
    drafts: switch (json['drafts']) {
      final v? => [for (final e in v as List) NoteDraft.fromJson(e as Json)],
      _ => throw const FormatException('drafts'),
    },
  );

  final List<NoteDraft> drafts;

  Json toJson() => {
    'drafts': [for (final e in drafts) e.toJson()],
  };
}

final class NoteInsertBlock extends NoteOperation {
  const NoteInsertBlock({required this.block, this.after, this.before});

  factory NoteInsertBlock.fromJson(Json json) => json['type'] != 'insert'
      ? throw const FormatException('type')
      : NoteInsertBlock(
          block: switch (json['block']) {
            final v? => NoteBlockInput.fromJson(v as Json),
            _ => throw const FormatException('block'),
          },
          after: switch (json['after']) {
            null => null,
            final v => v as String,
          },
          before: switch (json['before']) {
            null => null,
            final v => v as String,
          },
        );

  final NoteBlockInput block;
  final String? after;
  final String? before;

  @override
  Json toJson() => {
    'type': 'insert',
    'block': block.toJson(),
    if (after != null) 'after': after!,
    if (before != null) 'before': before!,
  };
}

final class NoteMoveBlock extends NoteOperation {
  const NoteMoveBlock({required this.block, this.after, this.before});

  factory NoteMoveBlock.fromJson(Json json) => json['type'] != 'move'
      ? throw const FormatException('type')
      : NoteMoveBlock(
          block: switch (json['block']) {
            final v? => v as String,
            _ => throw const FormatException('block'),
          },
          after: switch (json['after']) {
            null => null,
            final v => v as String,
          },
          before: switch (json['before']) {
            null => null,
            final v => v as String,
          },
        );

  final String block;
  final String? after;
  final String? before;

  @override
  Json toJson() => {
    'type': 'move',
    'block': block,
    if (after != null) 'after': after!,
    if (before != null) 'before': before!,
  };
}

sealed class NoteOperation {
  const NoteOperation();

  factory NoteOperation.fromJson(Json json) => switch (json['type']) {
    'insert' => NoteInsertBlock.fromJson(json),
    'change' => NoteChangeBlock.fromJson(json),
    'move' => NoteMoveBlock.fromJson(json),
    'remove' => NoteRemoveBlock.fromJson(json),
    'title' => NoteSetTitle.fromJson(json),
    'layout' => NoteSetLayout.fromJson(json),
    final v => throw FormatException('Unknown NoteOperation: $v'),
  };

  Json toJson();
}

final class NotePage {
  const NotePage({
    required this.page,
    required this.blocks,
    required this.links,
    required this.linkedFrom,
    this.shownAs,
    this.chapterTitles,
  });

  factory NotePage.fromJson(Json json) => NotePage(
    page: switch (json['page']) {
      final v? => NotePageCard.fromJson(v as Json),
      _ => throw const FormatException('page'),
    },
    blocks: switch (json['blocks']) {
      final v? => [for (final e in v as List) NoteBlock.fromJson(e as Json)],
      _ => throw const FormatException('blocks'),
    },
    links: switch (json['links']) {
      final v? => [for (final e in v as List) NotePageLink.fromJson(e as Json)],
      _ => throw const FormatException('links'),
    },
    linkedFrom: switch (json['linkedFrom']) {
      final v? => [for (final e in v as List) NotePageLink.fromJson(e as Json)],
      _ => throw const FormatException('linkedFrom'),
    },
    shownAs: switch (json['shownAs']) {
      null => null,
      final v => v as String,
    },
    chapterTitles: switch (json['chapterTitles']) {
      null => null,
      final v => [
        for (final e in v as List) NoteBlockChapter.fromJson(e as Json),
      ],
    },
  );

  final NotePageCard page;
  final List<NoteBlock> blocks;
  final List<NotePageLink> links;
  final List<NotePageLink> linkedFrom;
  final String? shownAs;
  final List<NoteBlockChapter>? chapterTitles;

  Json toJson() => {
    'page': page.toJson(),
    'blocks': [for (final e in blocks) e.toJson()],
    'links': [for (final e in links) e.toJson()],
    'linkedFrom': [for (final e in linkedFrom) e.toJson()],
    if (shownAs != null) 'shownAs': shownAs!,
    if (chapterTitles != null)
      'chapterTitles': [for (final e in chapterTitles!) e.toJson()],
  };
}

final class NotePageCard {
  const NotePageCard({
    required this.id,
    required this.title,
    required this.kind,
    this.book,
    this.chapter,
    this.chapterTitle,
    required this.layout,
    required this.author,
    required this.revision,
    required this.preview,
    this.found,
    required this.createdAt,
    required this.updatedAt,
  });

  factory NotePageCard.fromJson(Json json) => NotePageCard(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapterTitle: switch (json['chapterTitle']) {
      null => null,
      final v => v as String,
    },
    layout: switch (json['layout']) {
      final v? => v as String,
      _ => throw const FormatException('layout'),
    },
    author: switch (json['author']) {
      final v? => NoteAuthor.fromJson(v),
      _ => throw const FormatException('author'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    preview: switch (json['preview']) {
      final v? => v as String,
      _ => throw const FormatException('preview'),
    },
    found: switch (json['found']) {
      null => null,
      final v => v as String,
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
  );

  final String id;
  final String title;
  final String kind;
  final String? book;
  final int? chapter;
  final String? chapterTitle;
  final String layout;
  final NoteAuthor author;
  final int revision;
  final String preview;
  final String? found;
  final int createdAt;
  final int updatedAt;

  Json toJson() => {
    'id': id,
    'title': title,
    'kind': kind,
    if (book != null) 'book': book!,
    if (chapter != null) 'chapter': chapter!,
    if (chapterTitle != null) 'chapterTitle': chapterTitle!,
    'layout': layout,
    'author': author.toJson(),
    'revision': revision,
    'preview': preview,
    if (found != null) 'found': found!,
    'createdAt': createdAt,
    'updatedAt': updatedAt,
  };
}

final class NotePageChange {
  const NotePageChange({
    required this.id,
    required this.origin,
    this.summary,
    required this.added,
    required this.changed,
    required this.moved,
    required this.removed,
    required this.pagesAdded,
    required this.pagesRemoved,
    required this.restyled,
    required this.pages,
    required this.createdAt,
    this.undoneAt,
  });

  factory NotePageChange.fromJson(Json json) => NotePageChange(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    origin: switch (json['origin']) {
      final v? => NotePageChangeOrigin.fromJson(v),
      _ => throw const FormatException('origin'),
    },
    summary: switch (json['summary']) {
      null => null,
      final v => v as String,
    },
    added: switch (json['added']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('added'),
    },
    changed: switch (json['changed']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('changed'),
    },
    moved: switch (json['moved']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('moved'),
    },
    removed: switch (json['removed']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('removed'),
    },
    pagesAdded: switch (json['pagesAdded']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('pagesAdded'),
    },
    pagesRemoved: switch (json['pagesRemoved']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('pagesRemoved'),
    },
    restyled: switch (json['restyled']) {
      final v? => v as bool,
      _ => throw const FormatException('restyled'),
    },
    pages: switch (json['pages']) {
      final v? => [
        for (final e in v as List) NotePageTouched.fromJson(e as Json),
      ],
      _ => throw const FormatException('pages'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    undoneAt: switch (json['undoneAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String id;
  final NotePageChangeOrigin origin;
  final String? summary;
  final int added;
  final int changed;
  final int moved;
  final int removed;
  final int pagesAdded;
  final int pagesRemoved;
  final bool restyled;
  final List<NotePageTouched> pages;
  final int createdAt;
  final int? undoneAt;

  Json toJson() => {
    'id': id,
    'origin': origin.toJson(),
    if (summary != null) 'summary': summary!,
    'added': added,
    'changed': changed,
    'moved': moved,
    'removed': removed,
    'pagesAdded': pagesAdded,
    'pagesRemoved': pagesRemoved,
    'restyled': restyled,
    'pages': [for (final e in pages) e.toJson()],
    'createdAt': createdAt,
    if (undoneAt != null) 'undoneAt': undoneAt!,
  };
}

enum NotePageChangeOrigin {
  reader('reader'),
  talk('talk'),
  chat('chat'),
  tidy('tidy');

  const NotePageChangeOrigin(this.wire);
  final String wire;

  static NotePageChangeOrigin fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown NotePageChangeOrigin: $value'),
  );

  String toJson() => wire;
}

final class NotePageChanged {
  const NotePageChanged({
    required this.page,
    required this.change,
    required this.blocks,
  });

  factory NotePageChanged.fromJson(Json json) => NotePageChanged(
    page: switch (json['page']) {
      final v? => NotePageCard.fromJson(v as Json),
      _ => throw const FormatException('page'),
    },
    change: switch (json['change']) {
      final v? => NotePageChange.fromJson(v as Json),
      _ => throw const FormatException('change'),
    },
    blocks: switch (json['blocks']) {
      final v? => [for (final e in v as List) NoteBlock.fromJson(e as Json)],
      _ => throw const FormatException('blocks'),
    },
  );

  final NotePageCard page;
  final NotePageChange change;
  final List<NoteBlock> blocks;

  Json toJson() => {
    'page': page.toJson(),
    'change': change.toJson(),
    'blocks': [for (final e in blocks) e.toJson()],
  };
}

final class NotePageConflict {
  const NotePageConflict({
    required this.code,
    required this.page,
    required this.blocks,
    required this.gone,
  });

  factory NotePageConflict.fromJson(Json json) => NotePageConflict(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    page: switch (json['page']) {
      final v? => NotePageCard.fromJson(v as Json),
      _ => throw const FormatException('page'),
    },
    blocks: switch (json['blocks']) {
      final v? => [for (final e in v as List) NoteBlock.fromJson(e as Json)],
      _ => throw const FormatException('blocks'),
    },
    gone: switch (json['gone']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('gone'),
    },
  );

  final String code;
  final NotePageCard page;
  final List<NoteBlock> blocks;
  final List<String> gone;

  Json toJson() => {
    'code': code,
    'page': page.toJson(),
    'blocks': [for (final e in blocks) e.toJson()],
    'gone': gone,
  };
}

final class NotePageEdit {
  const NotePageEdit({
    required this.operationId,
    required this.revision,
    required this.operations,
  });

  factory NotePageEdit.fromJson(Json json) => NotePageEdit(
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    operations: switch (json['operations']) {
      final v? => [
        for (final e in v as List) NoteOperation.fromJson(e as Json),
      ],
      _ => throw const FormatException('operations'),
    },
  );

  final String operationId;
  final int revision;
  final List<NoteOperation> operations;

  Json toJson() => {
    'operationId': operationId,
    'revision': revision,
    'operations': [for (final e in operations) e.toJson()],
  };
}

final class NotePageHistory {
  const NotePageHistory({required this.changes, this.next});

  factory NotePageHistory.fromJson(Json json) => NotePageHistory(
    changes: switch (json['changes']) {
      final v? => [
        for (final e in v as List) NotePageChange.fromJson(e as Json),
      ],
      _ => throw const FormatException('changes'),
    },
    next: switch (json['next']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final List<NotePageChange> changes;
  final int? next;

  Json toJson() => {
    'changes': [for (final e in changes) e.toJson()],
    if (next != null) 'next': next!,
  };
}

final class NotePageInput {
  const NotePageInput({
    required this.operationId,
    this.id,
    required this.title,
    this.kind = 'page',
    this.book,
    this.layout = 'plain',
    this.blocks,
  });

  factory NotePageInput.fromJson(Json json) => NotePageInput(
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    id: switch (json['id']) {
      null => null,
      final v => v as String,
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    kind: switch (json['kind']) {
      null => 'page',
      final v => v as String,
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    layout: switch (json['layout']) {
      null => 'plain',
      final v => v as String,
    },
    blocks: switch (json['blocks']) {
      null => null,
      final v => [
        for (final e in v as List) NoteBlockInput.fromJson(e as Json),
      ],
    },
  );

  final String operationId;
  final String? id;
  final String title;
  final String kind;
  final String? book;
  final String layout;
  final List<NoteBlockInput>? blocks;

  Json toJson() => {
    'operationId': operationId,
    if (id != null) 'id': id!,
    'title': title,
    'kind': kind,
    if (book != null) 'book': book!,
    'layout': layout,
    if (blocks != null) 'blocks': [for (final e in blocks!) e.toJson()],
  };
}

final class NotePageKept {
  const NotePageKept({
    required this.page,
    required this.title,
    required this.what,
    this.block,
    required this.text,
  });

  factory NotePageKept.fromJson(Json json) => NotePageKept(
    page: switch (json['page']) {
      final v? => v as String,
      _ => throw const FormatException('page'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    what: switch (json['what']) {
      final v? => v as String,
      _ => throw const FormatException('what'),
    },
    block: switch (json['block']) {
      null => null,
      final v => v as String,
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
  );

  final String page;
  final String title;
  final String what;
  final String? block;
  final String text;

  Json toJson() => {
    'page': page,
    'title': title,
    'what': what,
    if (block != null) 'block': block!,
    'text': text,
  };
}

final class NotePageLink {
  const NotePageLink({
    required this.page,
    required this.title,
    required this.kind,
    this.book,
    required this.block,
    required this.text,
  });

  factory NotePageLink.fromJson(Json json) => NotePageLink(
    page: switch (json['page']) {
      final v? => v as String,
      _ => throw const FormatException('page'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    block: switch (json['block']) {
      final v? => v as String,
      _ => throw const FormatException('block'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
  );

  final String page;
  final String title;
  final String kind;
  final String? book;
  final String block;
  final String text;

  Json toJson() => {
    'page': page,
    'title': title,
    'kind': kind,
    if (book != null) 'book': book!,
    'block': block,
    'text': text,
  };
}

final class NotePageTouched {
  const NotePageTouched({
    required this.page,
    required this.title,
    required this.revision,
  });

  factory NotePageTouched.fromJson(Json json) => NotePageTouched(
    page: switch (json['page']) {
      final v? => v as String,
      _ => throw const FormatException('page'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
  );

  final String page;
  final String title;
  final int revision;

  Json toJson() => {'page': page, 'title': title, 'revision': revision};
}

final class NotePageUndone {
  const NotePageUndone({
    required this.change,
    required this.pages,
    required this.removed,
    required this.kept,
  });

  factory NotePageUndone.fromJson(Json json) => NotePageUndone(
    change: switch (json['change']) {
      final v? => NotePageChange.fromJson(v as Json),
      _ => throw const FormatException('change'),
    },
    pages: switch (json['pages']) {
      final v? => [for (final e in v as List) NotePageCard.fromJson(e as Json)],
      _ => throw const FormatException('pages'),
    },
    removed: switch (json['removed']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('removed'),
    },
    kept: switch (json['kept']) {
      final v? => [for (final e in v as List) NotePageKept.fromJson(e as Json)],
      _ => throw const FormatException('kept'),
    },
  );

  final NotePageChange change;
  final List<NotePageCard> pages;
  final List<String> removed;
  final List<NotePageKept> kept;

  Json toJson() => {
    'change': change.toJson(),
    'pages': [for (final e in pages) e.toJson()],
    'removed': removed,
    'kept': [for (final e in kept) e.toJson()],
  };
}

final class NotePages {
  const NotePages({required this.pages, this.next});

  factory NotePages.fromJson(Json json) => NotePages(
    pages: switch (json['pages']) {
      final v? => [for (final e in v as List) NotePageCard.fromJson(e as Json)],
      _ => throw const FormatException('pages'),
    },
    next: switch (json['next']) {
      null => null,
      final v => v as String,
    },
  );

  final List<NotePageCard> pages;
  final String? next;

  Json toJson() => {
    'pages': [for (final e in pages) e.toJson()],
    if (next != null) 'next': next!,
  };
}

final class NotePlace {
  const NotePlace({required this.href, required this.start, required this.end});

  factory NotePlace.fromJson(Json json) => NotePlace(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
  );

  final String href;
  final int start;
  final int end;

  Json toJson() => {'href': href, 'start': start, 'end': end};
}

final class NoteQuestion {
  const NoteQuestion({
    required this.page,
    required this.title,
    required this.block,
    required this.text,
    this.chapter,
    this.chapterTitle,
  });

  factory NoteQuestion.fromJson(Json json) => NoteQuestion(
    page: switch (json['page']) {
      final v? => v as String,
      _ => throw const FormatException('page'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    block: switch (json['block']) {
      final v? => v as String,
      _ => throw const FormatException('block'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapterTitle: switch (json['chapterTitle']) {
      null => null,
      final v => v as String,
    },
  );

  final String page;
  final String title;
  final String block;
  final String text;
  final int? chapter;
  final String? chapterTitle;

  Json toJson() => {
    'page': page,
    'title': title,
    'block': block,
    'text': text,
    if (chapter != null) 'chapter': chapter!,
    if (chapterTitle != null) 'chapterTitle': chapterTitle!,
  };
}

final class NoteRemoveBlock extends NoteOperation {
  const NoteRemoveBlock({required this.block});

  factory NoteRemoveBlock.fromJson(Json json) => json['type'] != 'remove'
      ? throw const FormatException('type')
      : NoteRemoveBlock(
          block: switch (json['block']) {
            final v? => v as String,
            _ => throw const FormatException('block'),
          },
        );

  final String block;

  @override
  Json toJson() => {'type': 'remove', 'block': block};
}

final class NoteRestore {
  const NoteRestore({required this.revision, required this.expectedRevision});

  factory NoteRestore.fromJson(Json json) => NoteRestore(
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    expectedRevision: switch (json['expectedRevision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expectedRevision'),
    },
  );

  final int revision;
  final int expectedRevision;

  Json toJson() => {'revision': revision, 'expectedRevision': expectedRevision};
}

final class NoteReview {
  const NoteReview({required this.note, this.spot});

  factory NoteReview.fromJson(Json json) => NoteReview(
    note: switch (json['note']) {
      final v? => ReaderNote.fromJson(v as Json),
      _ => throw const FormatException('note'),
    },
    spot: switch (json['spot']) {
      null => null,
      final v => NoteSpot.fromJson(v as Json),
    },
  );

  final ReaderNote note;
  final NoteSpot? spot;

  Json toJson() => {
    'note': note.toJson(),
    if (spot != null) 'spot': spot!.toJson(),
  };
}

final class NoteReviews {
  const NoteReviews({required this.reviews});

  factory NoteReviews.fromJson(Json json) => NoteReviews(
    reviews: switch (json['reviews']) {
      final v? => [for (final e in v as List) NoteReview.fromJson(e as Json)],
      _ => throw const FormatException('reviews'),
    },
  );

  final List<NoteReview> reviews;

  Json toJson() => {
    'reviews': [for (final e in reviews) e.toJson()],
  };
}

final class NoteRevision {
  const NoteRevision({
    required this.revision,
    required this.body,
    required this.quote,
    this.chapter,
    required this.reason,
    required this.createdAt,
    this.current,
    this.merged,
  });

  factory NoteRevision.fromJson(Json json) => NoteRevision(
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    reason: switch (json['reason']) {
      final v? => v as String,
      _ => throw const FormatException('reason'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    current: switch (json['current']) {
      null => null,
      final v => v as bool,
    },
    merged: switch (json['merged']) {
      null => null,
      final v => v as String,
    },
  );

  final int revision;
  final String body;
  final String quote;
  final int? chapter;
  final String reason;
  final int createdAt;
  final bool? current;
  final String? merged;

  Json toJson() => {
    'revision': revision,
    'body': body,
    'quote': quote,
    if (chapter != null) 'chapter': chapter!,
    'reason': reason,
    'createdAt': createdAt,
    if (current != null) 'current': current!,
    if (merged != null) 'merged': merged!,
  };
}

final class NoteRevisions {
  const NoteRevisions({required this.revisions});

  factory NoteRevisions.fromJson(Json json) => NoteRevisions(
    revisions: switch (json['revisions']) {
      final v? => [for (final e in v as List) NoteRevision.fromJson(e as Json)],
      _ => throw const FormatException('revisions'),
    },
  );

  final List<NoteRevision> revisions;

  Json toJson() => {
    'revisions': [for (final e in revisions) e.toJson()],
  };
}

final class NoteRule {
  const NoteRule({
    required this.id,
    required this.words,
    this.book,
    this.bookTitle,
    required this.author,
    this.setAsideBy,
  });

  factory NoteRule.fromJson(Json json) => NoteRule(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    words: switch (json['words']) {
      final v? => v as String,
      _ => throw const FormatException('words'),
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    bookTitle: switch (json['bookTitle']) {
      null => null,
      final v => v as String,
    },
    author: switch (json['author']) {
      final v? => NoteAuthor.fromJson(v),
      _ => throw const FormatException('author'),
    },
    setAsideBy: switch (json['setAsideBy']) {
      null => null,
      final v => NewerNoteRule.fromJson(v as Json),
    },
  );

  final String id;
  final String words;
  final String? book;
  final String? bookTitle;
  final NoteAuthor author;
  final NewerNoteRule? setAsideBy;

  Json toJson() => {
    'id': id,
    'words': words,
    if (book != null) 'book': book!,
    if (bookTitle != null) 'bookTitle': bookTitle!,
    'author': author.toJson(),
    if (setAsideBy != null) 'setAsideBy': setAsideBy!.toJson(),
  };
}

final class NoteRuleInput {
  const NoteRuleInput({this.id, required this.words, this.book});

  factory NoteRuleInput.fromJson(Json json) => NoteRuleInput(
    id: switch (json['id']) {
      null => null,
      final v => v as String,
    },
    words: switch (json['words']) {
      final v? => v as String,
      _ => throw const FormatException('words'),
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
  );

  final String? id;
  final String words;
  final String? book;

  Json toJson() => {
    if (id != null) 'id': id!,
    'words': words,
    if (book != null) 'book': book!,
  };
}

final class NoteScrap {
  const NoteScrap({
    required this.id,
    required this.kind,
    required this.quote,
    required this.text,
    this.chapter,
    this.chapterTitle,
    this.href,
    this.start,
    this.end,
    this.thread,
    required this.createdAt,
  });

  factory NoteScrap.fromJson(Json json) => NoteScrap(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapterTitle: switch (json['chapterTitle']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    start: switch (json['start']) {
      null => null,
      final v => (v as num).toInt(),
    },
    end: switch (json['end']) {
      null => null,
      final v => (v as num).toInt(),
    },
    thread: switch (json['thread']) {
      null => null,
      final v => v as String,
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
  );

  final String id;
  final String kind;
  final String quote;
  final String text;
  final int? chapter;
  final String? chapterTitle;
  final String? href;
  final int? start;
  final int? end;
  final String? thread;
  final int createdAt;

  Json toJson() => {
    'id': id,
    'kind': kind,
    'quote': quote,
    'text': text,
    if (chapter != null) 'chapter': chapter!,
    if (chapterTitle != null) 'chapterTitle': chapterTitle!,
    if (href != null) 'href': href!,
    if (start != null) 'start': start!,
    if (end != null) 'end': end!,
    if (thread != null) 'thread': thread!,
    'createdAt': createdAt,
  };
}

final class NoteSearchHit {
  const NoteSearchHit({
    required this.noteId,
    required this.editionId,
    required this.href,
    required this.question,
    required this.quote,
    required this.reflection,
    required this.revision,
  });

  factory NoteSearchHit.fromJson(Json json) => NoteSearchHit(
    noteId: switch (json['noteId']) {
      final v? => v as String,
      _ => throw const FormatException('noteId'),
    },
    editionId: switch (json['editionId']) {
      final v? => v as String,
      _ => throw const FormatException('editionId'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    question: switch (json['question']) {
      final v? => v as String,
      _ => throw const FormatException('question'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    reflection: switch (json['reflection']) {
      final v? => v as String,
      _ => throw const FormatException('reflection'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
  );

  final String noteId;
  final String editionId;
  final String href;
  final String question;
  final String quote;
  final String reflection;
  final int revision;

  Json toJson() => {
    'noteId': noteId,
    'editionId': editionId,
    'href': href,
    'question': question,
    'quote': quote,
    'reflection': reflection,
    'revision': revision,
  };
}

final class NoteSetLayout extends NoteOperation {
  const NoteSetLayout({required this.layout});

  factory NoteSetLayout.fromJson(Json json) => json['type'] != 'layout'
      ? throw const FormatException('type')
      : NoteSetLayout(
          layout: switch (json['layout']) {
            final v? => v as String,
            _ => throw const FormatException('layout'),
          },
        );

  final String layout;

  @override
  Json toJson() => {'type': 'layout', 'layout': layout};
}

final class NoteSetTitle extends NoteOperation {
  const NoteSetTitle({required this.title});

  factory NoteSetTitle.fromJson(Json json) => json['type'] != 'title'
      ? throw const FormatException('type')
      : NoteSetTitle(
          title: switch (json['title']) {
            final v? => v as String,
            _ => throw const FormatException('title'),
          },
        );

  final String title;

  @override
  Json toJson() => {'type': 'title', 'title': title};
}

final class NoteSource {
  const NoteSource({
    required this.kind,
    this.id,
    this.thread,
    this.book,
    this.edition,
    this.href,
    this.start,
    this.end,
    this.chapter,
  });

  factory NoteSource.fromJson(Json json) => NoteSource(
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    id: switch (json['id']) {
      null => null,
      final v => v as String,
    },
    thread: switch (json['thread']) {
      null => null,
      final v => v as String,
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    edition: switch (json['edition']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    start: switch (json['start']) {
      null => null,
      final v => (v as num).toInt(),
    },
    end: switch (json['end']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String kind;
  final String? id;
  final String? thread;
  final String? book;
  final String? edition;
  final String? href;
  final int? start;
  final int? end;
  final int? chapter;

  Json toJson() => {
    'kind': kind,
    if (id != null) 'id': id!,
    if (thread != null) 'thread': thread!,
    if (book != null) 'book': book!,
    if (edition != null) 'edition': edition!,
    if (href != null) 'href': href!,
    if (start != null) 'start': start!,
    if (end != null) 'end': end!,
    if (chapter != null) 'chapter': chapter!,
  };
}

final class NoteSpan {
  const NoteSpan({required this.end, this.marks});

  factory NoteSpan.fromJson(Json json) => NoteSpan(
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    marks: switch (json['marks']) {
      null => null,
      final v => {
        for (final e in (v as Map).entries) e.key as String: e.value as Object,
      },
    },
  );

  final int end;
  final Map<String, Object>? marks;

  Json toJson() => {'end': end, if (marks != null) 'marks': marks!};
}

final class NoteSpot {
  const NoteSpot({
    required this.href,
    required this.start,
    required this.end,
    required this.text,
    this.chapter,
  });

  factory NoteSpot.fromJson(Json json) => NoteSpot(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String href;
  final int start;
  final int end;
  final String text;
  final int? chapter;

  Json toJson() => {
    'href': href,
    'start': start,
    'end': end,
    'text': text,
    if (chapter != null) 'chapter': chapter!,
  };
}

final class NoteSuggestion {
  const NoteSuggestion({
    required this.id,
    required this.kind,
    required this.bookId,
    required this.note,
    this.other,
    this.value,
    required this.after,
    required this.reason,
  });

  factory NoteSuggestion.fromJson(Json json) => NoteSuggestion(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    bookId: switch (json['bookId']) {
      final v? => v as String,
      _ => throw const FormatException('bookId'),
    },
    note: switch (json['note']) {
      final v? => ReaderNote.fromJson(v as Json),
      _ => throw const FormatException('note'),
    },
    other: switch (json['other']) {
      null => null,
      final v => ReaderNote.fromJson(v as Json),
    },
    value: switch (json['value']) {
      null => null,
      final v => v as String,
    },
    after: switch (json['after']) {
      final v? => ReaderNote.fromJson(v as Json),
      _ => throw const FormatException('after'),
    },
    reason: switch (json['reason']) {
      final v? => v as String,
      _ => throw const FormatException('reason'),
    },
  );

  final String id;
  final String kind;
  final String bookId;
  final ReaderNote note;
  final ReaderNote? other;
  final String? value;
  final ReaderNote after;
  final String reason;

  Json toJson() => {
    'id': id,
    'kind': kind,
    'bookId': bookId,
    'note': note.toJson(),
    if (other != null) 'other': other!.toJson(),
    if (value != null) 'value': value!,
    'after': after.toJson(),
    'reason': reason,
  };
}

final class NoteSuggestions {
  const NoteSuggestions({required this.suggestions});

  factory NoteSuggestions.fromJson(Json json) => NoteSuggestions(
    suggestions: switch (json['suggestions']) {
      final v? => [
        for (final e in v as List) NoteSuggestion.fromJson(e as Json),
      ],
      _ => throw const FormatException('suggestions'),
    },
  );

  final List<NoteSuggestion> suggestions;

  Json toJson() => {
    'suggestions': [for (final e in suggestions) e.toJson()],
  };
}

final class NoteTrial {
  const NoteTrial({
    required this.id,
    required this.page,
    this.rule,
    this.layout,
    required this.blocks,
    required this.changes,
  });

  factory NoteTrial.fromJson(Json json) => NoteTrial(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    page: switch (json['page']) {
      final v? => v as String,
      _ => throw const FormatException('page'),
    },
    rule: switch (json['rule']) {
      null => null,
      final v => v as String,
    },
    layout: switch (json['layout']) {
      null => null,
      final v => v as String,
    },
    blocks: switch (json['blocks']) {
      final v? => [for (final e in v as List) NoteBlock.fromJson(e as Json)],
      _ => throw const FormatException('blocks'),
    },
    changes: switch (json['changes']) {
      final v? => v as bool,
      _ => throw const FormatException('changes'),
    },
  );

  final String id;
  final String page;
  final String? rule;
  final String? layout;
  final List<NoteBlock> blocks;
  final bool changes;

  Json toJson() => {
    'id': id,
    'page': page,
    if (rule != null) 'rule': rule!,
    if (layout != null) 'layout': layout!,
    'blocks': [for (final e in blocks) e.toJson()],
    'changes': changes,
  };
}

final class NoteTrialKept {
  const NoteTrialKept({required this.way, this.change});

  factory NoteTrialKept.fromJson(Json json) => NoteTrialKept(
    way: switch (json['way']) {
      final v? => NotebookWay.fromJson(v as Json),
      _ => throw const FormatException('way'),
    },
    change: switch (json['change']) {
      null => null,
      final v => v as String,
    },
  );

  final NotebookWay way;
  final String? change;

  Json toJson() => {'way': way.toJson(), if (change != null) 'change': change!};
}

final class NoteTrialRequest {
  const NoteTrialRequest({
    required this.operationId,
    required this.page,
    this.rule,
    this.layout,
  });

  factory NoteTrialRequest.fromJson(Json json) => NoteTrialRequest(
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    page: switch (json['page']) {
      final v? => v as String,
      _ => throw const FormatException('page'),
    },
    rule: switch (json['rule']) {
      null => null,
      final v => v as String,
    },
    layout: switch (json['layout']) {
      null => null,
      final v => v as String,
    },
  );

  final String operationId;
  final String page;
  final String? rule;
  final String? layout;

  Json toJson() => {
    'operationId': operationId,
    'page': page,
    if (rule != null) 'rule': rule!,
    if (layout != null) 'layout': layout!,
  };
}

final class NotebookBook {
  const NotebookBook({
    required this.book,
    required this.title,
    required this.pages,
    required this.notes,
    required this.updatedAt,
  });

  factory NotebookBook.fromJson(Json json) => NotebookBook(
    book: switch (json['book']) {
      final v? => v as String,
      _ => throw const FormatException('book'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    pages: switch (json['pages']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('pages'),
    },
    notes: switch (json['notes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('notes'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
  );

  final String book;
  final String title;
  final int pages;
  final int notes;
  final int updatedAt;

  Json toJson() => {
    'book': book,
    'title': title,
    'pages': pages,
    'notes': notes,
    'updatedAt': updatedAt,
  };
}

final class NotebookHome {
  const NotebookHome({
    required this.recent,
    required this.books,
    this.worthKnowing,
    this.resting,
  });

  factory NotebookHome.fromJson(Json json) => NotebookHome(
    recent: switch (json['recent']) {
      final v? => [for (final e in v as List) NotePageCard.fromJson(e as Json)],
      _ => throw const FormatException('recent'),
    },
    books: switch (json['books']) {
      final v? => [for (final e in v as List) NotebookBook.fromJson(e as Json)],
      _ => throw const FormatException('books'),
    },
    worthKnowing: switch (json['worthKnowing']) {
      null => null,
      final v => NotebookInsight.fromJson(v as Json),
    },
    resting: switch (json['resting']) {
      null => null,
      final v => v as String,
    },
  );

  final List<NotePageCard> recent;
  final List<NotebookBook> books;
  final NotebookInsight? worthKnowing;
  final String? resting;

  Json toJson() => {
    'recent': [for (final e in recent) e.toJson()],
    'books': [for (final e in books) e.toJson()],
    if (worthKnowing != null) 'worthKnowing': worthKnowing!.toJson(),
    if (resting != null) 'resting': resting!,
  };
}

final class NotebookInsight {
  const NotebookInsight({
    required this.text,
    required this.change,
    required this.page,
    this.first,
  });

  factory NotebookInsight.fromJson(Json json) => NotebookInsight(
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    change: switch (json['change']) {
      final v? => v as String,
      _ => throw const FormatException('change'),
    },
    page: switch (json['page']) {
      final v? => v as String,
      _ => throw const FormatException('page'),
    },
    first: switch (json['first']) {
      null => null,
      final v => v as bool,
    },
  );

  final String text;
  final String change;
  final String page;
  final bool? first;

  Json toJson() => {
    'text': text,
    'change': change,
    'page': page,
    if (first != null) 'first': first!,
  };
}

final class NotebookLayoutInput {
  const NotebookLayoutInput({required this.layout});

  factory NotebookLayoutInput.fromJson(Json json) => NotebookLayoutInput(
    layout: switch (json['layout']) {
      final v? => v as String,
      _ => throw const FormatException('layout'),
    },
  );

  final String layout;

  Json toJson() => {'layout': layout};
}

final class NotebookPage {
  const NotebookPage({required this.notes, required this.more, this.forms});

  factory NotebookPage.fromJson(Json json) => NotebookPage(
    notes: switch (json['notes']) {
      final v? => [
        for (final e in v as List) DisplayCinemaNote.fromJson(e as Json),
      ],
      _ => throw const FormatException('notes'),
    },
    more: switch (json['more']) {
      final v? => v as bool,
      _ => throw const FormatException('more'),
    },
    forms: switch (json['forms']) {
      null => null,
      final v => {
        for (final e in (v as Map).entries)
          e.key as String: [for (final e in e.value as List) e as String],
      },
    },
  );

  final List<DisplayCinemaNote> notes;
  final bool more;
  final Map<String, List<String>>? forms;

  Json toJson() => {
    'notes': [for (final e in notes) e.toJson()],
    'more': more,
    if (forms != null) 'forms': forms!,
  };
}

final class NotebookWay {
  const NotebookWay({
    required this.layout,
    required this.rules,
    this.page,
    this.bookTitle,
    this.trial,
    this.canTry,
  });

  factory NotebookWay.fromJson(Json json) => NotebookWay(
    layout: switch (json['layout']) {
      final v? => v as String,
      _ => throw const FormatException('layout'),
    },
    rules: switch (json['rules']) {
      final v? => [for (final e in v as List) NoteRule.fromJson(e as Json)],
      _ => throw const FormatException('rules'),
    },
    page: switch (json['page']) {
      null => null,
      final v => NotePage.fromJson(v as Json),
    },
    bookTitle: switch (json['bookTitle']) {
      null => null,
      final v => v as String,
    },
    trial: switch (json['trial']) {
      null => null,
      final v => NoteTrial.fromJson(v as Json),
    },
    canTry: switch (json['canTry']) {
      null => null,
      final v => v as bool,
    },
  );

  final String layout;
  final List<NoteRule> rules;
  final NotePage? page;
  final String? bookTitle;
  final NoteTrial? trial;
  final bool? canTry;

  Json toJson() => {
    'layout': layout,
    'rules': [for (final e in rules) e.toJson()],
    if (page != null) 'page': page!.toJson(),
    if (bookTitle != null) 'bookTitle': bookTitle!,
    if (trial != null) 'trial': trial!.toJson(),
    if (canTry != null) 'canTry': canTry!,
  };
}

final class OidcMethod {
  const OidcMethod({required this.name_});

  factory OidcMethod.fromJson(Json json) => OidcMethod(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
  );

  final String name_;

  Json toJson() => {'name': name_};
}

final class OnePageRequest {
  const OnePageRequest({required this.operationId});

  factory OnePageRequest.fromJson(Json json) => OnePageRequest(
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
  );

  final String operationId;

  Json toJson() => {'operationId': operationId};
}

final class OutsideProgress {
  const OutsideProgress({
    required this.total,
    required this.waiting,
    required this.found,
  });

  factory OutsideProgress.fromJson(Json json) => OutsideProgress(
    total: switch (json['total']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('total'),
    },
    waiting: switch (json['waiting']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('waiting'),
    },
    found: switch (json['found']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('found'),
    },
  );

  final int total;
  final int waiting;
  final int found;

  Json toJson() => {'total': total, 'waiting': waiting, 'found': found};
}

final class OutsideSource {
  const OutsideSource({
    required this.id,
    required this.name_,
    required this.on,
    required this.supplies,
    this.hosts,
  });

  factory OutsideSource.fromJson(Json json) => OutsideSource(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
    supplies: switch (json['supplies']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('supplies'),
    },
    hosts: switch (json['hosts']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final String id;
  final String name_;
  final bool on;
  final List<String> supplies;
  final List<String>? hosts;

  Json toJson() => {
    'id': id,
    'name': name_,
    'on': on,
    'supplies': supplies,
    if (hosts != null) 'hosts': hosts!,
  };
}

final class OutsideSourceOrder {
  const OutsideSourceOrder({required this.order});

  factory OutsideSourceOrder.fromJson(Json json) => OutsideSourceOrder(
    order: switch (json['order']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('order'),
    },
  );

  final List<String> order;

  Json toJson() => {'order': order};
}

final class OutsideSourceSwitch {
  const OutsideSourceSwitch({required this.on});

  factory OutsideSourceSwitch.fromJson(Json json) => OutsideSourceSwitch(
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
  );

  final bool on;

  Json toJson() => {'on': on};
}

final class OutsideSources {
  const OutsideSources({
    required this.people,
    required this.books,
    required this.authors,
  });

  factory OutsideSources.fromJson(Json json) => OutsideSources(
    people: switch (json['people']) {
      final v? => [
        for (final e in v as List) OutsideSource.fromJson(e as Json),
      ],
      _ => throw const FormatException('people'),
    },
    books: switch (json['books']) {
      final v? => [
        for (final e in v as List) OutsideSource.fromJson(e as Json),
      ],
      _ => throw const FormatException('books'),
    },
    authors: switch (json['authors']) {
      final v? => OutsideProgress.fromJson(v as Json),
      _ => throw const FormatException('authors'),
    },
  );

  final List<OutsideSource> people;
  final List<OutsideSource> books;
  final OutsideProgress authors;

  Json toJson() => {
    'people': [for (final e in people) e.toJson()],
    'books': [for (final e in books) e.toJson()],
    'authors': authors.toJson(),
  };
}

final class Owner {
  const Owner({required this.name_, required this.role});

  factory Owner.fromJson(Json json) => Owner(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    role: switch (json['role']) {
      final v? => v as String,
      _ => throw const FormatException('role'),
    },
  );

  final String name_;
  final String role;

  Json toJson() => {'name': name_, 'role': role};
}

final class OwnerVoice {
  const OwnerVoice({
    required this.id,
    required this.name_,
    required this.provider,
    required this.reason,
    required this.points,
    required this.version,
    required this.on,
    required this.yours,
  });

  factory OwnerVoice.fromJson(Json json) => OwnerVoice(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    reason: switch (json['reason']) {
      final v? => v as String,
      _ => throw const FormatException('reason'),
    },
    points: switch (json['points']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('points'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
    yours: switch (json['yours']) {
      final v? => v as bool,
      _ => throw const FormatException('yours'),
    },
  );

  final String id;
  final String name_;
  final String provider;
  final String reason;
  final List<String> points;
  final String version;
  final bool on;
  final bool yours;

  Json toJson() => {
    'id': id,
    'name': name_,
    'provider': provider,
    'reason': reason,
    'points': points,
    'version': version,
    'on': on,
    'yours': yours,
  };
}

final class OwnerVoiceChange {
  const OwnerVoiceChange({required this.on, this.agreed});

  factory OwnerVoiceChange.fromJson(Json json) => OwnerVoiceChange(
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
    agreed: switch (json['agreed']) {
      null => null,
      final v => v as String,
    },
  );

  final bool on;
  final String? agreed;

  Json toJson() => {'on': on, if (agreed != null) 'agreed': agreed!};
}

final class Passage {
  const Passage({required this.text, this.chapter});

  factory Passage.fromJson(Json json) => Passage(
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String text;
  final int? chapter;

  Json toJson() => {'text': text, if (chapter != null) 'chapter': chapter!};
}

final class PasskeyChallenge {
  const PasskeyChallenge({required this.ticket, required this.options});

  factory PasskeyChallenge.fromJson(Json json) => PasskeyChallenge(
    ticket: switch (json['ticket']) {
      final v? => v as String,
      _ => throw const FormatException('ticket'),
    },
    options: switch (json['options']) {
      final v? => v as Json,
      _ => throw const FormatException('options'),
    },
  );

  final String ticket;
  final Json options;

  Json toJson() => {'ticket': ticket, 'options': options};
}

final class PasskeyFinish {
  const PasskeyFinish({required this.ticket, required this.credential});

  factory PasskeyFinish.fromJson(Json json) => PasskeyFinish(
    ticket: switch (json['ticket']) {
      final v? => v as String,
      _ => throw const FormatException('ticket'),
    },
    credential: switch (json['credential']) {
      final v? => v as Json,
      _ => throw const FormatException('credential'),
    },
  );

  final String ticket;
  final Json credential;

  Json toJson() => {'ticket': ticket, 'credential': credential};
}

final class PasskeyPassword {
  const PasskeyPassword({required this.password});

  factory PasskeyPassword.fromJson(Json json) => PasskeyPassword(
    password: switch (json['password']) {
      final v? => v as String,
      _ => throw const FormatException('password'),
    },
  );

  final String password;

  Json toJson() => {'password': password};
}

enum PdfLayoutDirection {
  ltr('ltr'),
  rtl('rtl');

  const PdfLayoutDirection(this.wire);
  final String wire;

  static PdfLayoutDirection fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown PdfLayoutDirection: $value'),
  );

  String toJson() => wire;
}

final class PdfLayout {
  const PdfLayout({
    required this.text,
    required this.widths,
    required this.pages,
    this.comic,
    this.direction,
    this.series,
    this.number,
  });

  factory PdfLayout.fromJson(Json json) => PdfLayout(
    text: switch (json['text']) {
      final v? => v as bool,
      _ => throw const FormatException('text'),
    },
    widths: switch (json['widths']) {
      final v? => [for (final e in v as List) (e as num).toInt()],
      _ => throw const FormatException('widths'),
    },
    pages: switch (json['pages']) {
      final v? => [for (final e in v as List) PdfPage.fromJson(e as Json)],
      _ => throw const FormatException('pages'),
    },
    comic: switch (json['comic']) {
      null => null,
      final v => v as bool,
    },
    direction: switch (json['direction']) {
      null => null,
      final v => PdfLayoutDirection.fromJson(v),
    },
    series: switch (json['series']) {
      null => null,
      final v => v as String,
    },
    number: switch (json['number']) {
      null => null,
      final v => v as String,
    },
  );

  final bool text;
  final List<int> widths;
  final List<PdfPage> pages;
  final bool? comic;
  final PdfLayoutDirection? direction;
  final String? series;
  final String? number;

  Json toJson() => {
    'text': text,
    'widths': widths,
    'pages': [for (final e in pages) e.toJson()],
    if (comic != null) 'comic': comic!,
    if (direction != null) 'direction': direction!.toJson(),
    if (series != null) 'series': series!,
    if (number != null) 'number': number!,
  };
}

final class PdfPage {
  const PdfPage({
    required this.width,
    required this.height,
    required this.href,
    required this.offset,
  });

  factory PdfPage.fromJson(Json json) => PdfPage(
    width: switch (json['width']) {
      final v? => _number(v),
      _ => throw const FormatException('width'),
    },
    height: switch (json['height']) {
      final v? => _number(v),
      _ => throw const FormatException('height'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
  );

  final double width;
  final double height;
  final String href;
  final int offset;

  Json toJson() => {
    'width': width,
    'height': height,
    'href': href,
    'offset': offset,
  };
}

final class PdfWord {
  const PdfWord({
    required this.start,
    required this.end,
    required this.x,
    required this.y,
    required this.w,
    required this.h,
    required this.text,
  });

  factory PdfWord.fromJson(Json json) => PdfWord(
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    x: switch (json['x']) {
      final v? => _number(v),
      _ => throw const FormatException('x'),
    },
    y: switch (json['y']) {
      final v? => _number(v),
      _ => throw const FormatException('y'),
    },
    w: switch (json['w']) {
      final v? => _number(v),
      _ => throw const FormatException('w'),
    },
    h: switch (json['h']) {
      final v? => _number(v),
      _ => throw const FormatException('h'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
  );

  final int start;
  final int end;
  final double x;
  final double y;
  final double w;
  final double h;
  final String text;

  Json toJson() => {
    'start': start,
    'end': end,
    'x': x,
    'y': y,
    'w': w,
    'h': h,
    'text': text,
  };
}

final class PdfWords {
  const PdfWords({required this.href, required this.words});

  factory PdfWords.fromJson(Json json) => PdfWords(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    words: switch (json['words']) {
      final v? => [for (final e in v as List) PdfWord.fromJson(e as Json)],
      _ => throw const FormatException('words'),
    },
  );

  final String href;
  final List<PdfWord> words;

  Json toJson() => {
    'href': href,
    'words': [for (final e in words) e.toJson()],
  };
}

enum PersonResultKind {
  person('person'),
  place('place');

  const PersonResultKind(this.wire);
  final String wire;

  static PersonResultKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown PersonResultKind: $value'),
  );

  String toJson() => wire;
}

final class PersonResult {
  const PersonResult({
    required this.name_,
    required this.kind,
    required this.bookId,
    required this.bookTitle,
    required this.mentions,
    required this.firstChapter,
  });

  factory PersonResult.fromJson(Json json) => PersonResult(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    kind: switch (json['kind']) {
      final v? => PersonResultKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    bookId: switch (json['bookId']) {
      final v? => v as String,
      _ => throw const FormatException('bookId'),
    },
    bookTitle: switch (json['bookTitle']) {
      final v? => v as String,
      _ => throw const FormatException('bookTitle'),
    },
    mentions: switch (json['mentions']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('mentions'),
    },
    firstChapter: switch (json['firstChapter']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('firstChapter'),
    },
  );

  final String name_;
  final PersonResultKind kind;
  final String bookId;
  final String bookTitle;
  final int mentions;
  final int firstChapter;

  Json toJson() => {
    'name': name_,
    'kind': kind.toJson(),
    'bookId': bookId,
    'bookTitle': bookTitle,
    'mentions': mentions,
    'firstChapter': firstChapter,
  };
}

enum PersonRole {
  admin('admin'),
  reader('reader');

  const PersonRole(this.wire);
  final String wire;

  static PersonRole fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown PersonRole: $value'),
  );

  String toJson() => wire;
}

final class PluginChange {
  const PluginChange({
    required this.kind,
    required this.id,
    required this.name_,
    required this.icon,
    this.from,
    required this.to,
    required this.how,
    required this.at,
    required this.canGoBack,
  });

  factory PluginChange.fromJson(Json json) => PluginChange(
    kind: switch (json['kind']) {
      final v? => PluginUpdateKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    icon: switch (json['icon']) {
      final v? => v as String,
      _ => throw const FormatException('icon'),
    },
    from: switch (json['from']) {
      null => null,
      final v => v as String,
    },
    to: switch (json['to']) {
      final v? => v as String,
      _ => throw const FormatException('to'),
    },
    how: switch (json['how']) {
      final v? => PluginChangeHow.fromJson(v),
      _ => throw const FormatException('how'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    canGoBack: switch (json['canGoBack']) {
      final v? => v as bool,
      _ => throw const FormatException('canGoBack'),
    },
  );

  final PluginUpdateKind kind;
  final String id;
  final String name_;
  final String icon;
  final String? from;
  final String to;
  final PluginChangeHow how;
  final int at;
  final bool canGoBack;

  Json toJson() => {
    'kind': kind.toJson(),
    'id': id,
    'name': name_,
    'icon': icon,
    if (from != null) 'from': from!,
    'to': to,
    'how': how.toJson(),
    'at': at,
    'canGoBack': canGoBack,
  };
}

enum PluginChangeHow {
  owner('OWNER'),
  automatic('AUTOMATIC'),
  wentBack('WENT_BACK');

  const PluginChangeHow(this.wire);
  final String wire;

  static PluginChangeHow fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown PluginChangeHow: $value'),
  );

  String toJson() => wire;
}

final class PluginChannel {
  const PluginChannel({
    required this.namespace,
    required this.name_,
    required this.plugins,
    required this.curators,
    required this.verifiers,
    required this.maximumAge,
    required this.host,
    required this.sdk,
    required this.runner,
    required this.policy,
    this.helpers,
  });

  factory PluginChannel.fromJson(Json json) => PluginChannel(
    namespace: switch (json['namespace']) {
      final v? => v as String,
      _ => throw const FormatException('namespace'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    plugins: switch (json['plugins']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('plugins'),
    },
    curators: switch (json['curators']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('curators'),
    },
    verifiers: switch (json['verifiers']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('verifiers'),
    },
    maximumAge: switch (json['maximumAge']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('maximumAge'),
    },
    host: switch (json['host']) {
      final v? => v as String,
      _ => throw const FormatException('host'),
    },
    sdk: switch (json['sdk']) {
      final v? => v as String,
      _ => throw const FormatException('sdk'),
    },
    runner: switch (json['runner']) {
      final v? => v as String,
      _ => throw const FormatException('runner'),
    },
    policy: switch (json['policy']) {
      final v? => v as String,
      _ => throw const FormatException('policy'),
    },
    helpers: switch (json['helpers']) {
      null => null,
      final v => v as String,
    },
  );

  final String namespace;
  final String name_;
  final List<String> plugins;
  final List<String> curators;
  final List<String> verifiers;
  final int maximumAge;
  final String host;
  final String sdk;
  final String runner;
  final String policy;
  final String? helpers;

  Json toJson() => {
    'namespace': namespace,
    'name': name_,
    'plugins': plugins,
    'curators': curators,
    'verifiers': verifiers,
    'maximumAge': maximumAge,
    'host': host,
    'sdk': sdk,
    'runner': runner,
    'policy': policy,
    if (helpers != null) 'helpers': helpers!,
  };
}

final class PluginContract {
  const PluginContract({required this.contract, required this.version});

  factory PluginContract.fromJson(Json json) => PluginContract(
    contract: switch (json['contract']) {
      final v? => v as String,
      _ => throw const FormatException('contract'),
    },
    version: switch (json['version']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('version'),
    },
  );

  final String contract;
  final int version;

  Json toJson() => {'contract': contract, 'version': version};
}

final class PluginData {
  const PluginData({
    required this.sends,
    required this.to,
    required this.kept,
    required this.paidBy,
    required this.signIn,
  });

  factory PluginData.fromJson(Json json) => PluginData(
    sends: switch (json['sends']) {
      final v? => v as String,
      _ => throw const FormatException('sends'),
    },
    to: switch (json['to']) {
      final v? => v as String,
      _ => throw const FormatException('to'),
    },
    kept: switch (json['kept']) {
      final v? => v as String,
      _ => throw const FormatException('kept'),
    },
    paidBy: switch (json['paidBy']) {
      final v? => PluginPayer.fromJson(v),
      _ => throw const FormatException('paidBy'),
    },
    signIn: switch (json['signIn']) {
      final v? => PluginSignIn.fromJson(v),
      _ => throw const FormatException('signIn'),
    },
  );

  final String sends;
  final String to;
  final String kept;
  final PluginPayer paidBy;
  final PluginSignIn signIn;

  Json toJson() => {
    'sends': sends,
    'to': to,
    'kept': kept,
    'paidBy': paidBy.toJson(),
    'signIn': signIn.toJson(),
  };
}

final class PluginDeclaration {
  const PluginDeclaration({required this.provides, this.data});

  factory PluginDeclaration.fromJson(Json json) => PluginDeclaration(
    provides: switch (json['provides']) {
      final v? => [
        for (final e in v as List) PluginContract.fromJson(e as Json),
      ],
      _ => throw const FormatException('provides'),
    },
    data: switch (json['data']) {
      null => null,
      final v => PluginData.fromJson(v as Json),
    },
  );

  final List<PluginContract> provides;
  final PluginData? data;

  Json toJson() => {
    'provides': [for (final e in provides) e.toJson()],
    if (data != null) 'data': data!.toJson(),
  };
}

final class PluginDeveloper {
  const PluginDeveloper({required this.on, required this.kept});

  factory PluginDeveloper.fromJson(Json json) => PluginDeveloper(
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
    kept: switch (json['kept']) {
      final v? => v as bool,
      _ => throw const FormatException('kept'),
    },
  );

  final bool on;
  final bool kept;

  Json toJson() => {'on': on, 'kept': kept};
}

final class PluginDeveloperChange {
  const PluginDeveloperChange({required this.on});

  factory PluginDeveloperChange.fromJson(Json json) => PluginDeveloperChange(
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
  );

  final bool on;

  Json toJson() => {'on': on};
}

final class PluginFolder {
  const PluginFolder({
    required this.id,
    required this.directory,
    required this.ready,
    required this.waiting,
    required this.unreadable,
    this.lookedAt,
    this.problem,
  });

  factory PluginFolder.fromJson(Json json) => PluginFolder(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    directory: switch (json['directory']) {
      final v? => v as String,
      _ => throw const FormatException('directory'),
    },
    ready: switch (json['ready']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('ready'),
    },
    waiting: switch (json['waiting']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('waiting'),
    },
    unreadable: switch (json['unreadable']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('unreadable'),
    },
    lookedAt: switch (json['lookedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String directory;
  final int ready;
  final int waiting;
  final int unreadable;
  final int? lookedAt;
  final String? problem;

  Json toJson() => {
    'id': id,
    'directory': directory,
    'ready': ready,
    'waiting': waiting,
    'unreadable': unreadable,
    if (lookedAt != null) 'lookedAt': lookedAt!,
    if (problem != null) 'problem': problem!,
  };
}

final class PluginFolderChoice {
  const PluginFolderChoice({required this.directory});

  factory PluginFolderChoice.fromJson(Json json) => PluginFolderChoice(
    directory: switch (json['directory']) {
      final v? => v as String,
      _ => throw const FormatException('directory'),
    },
  );

  final String directory;

  Json toJson() => {'directory': directory};
}

final class PluginFolders {
  const PluginFolders({
    required this.label,
    this.help,
    required this.folders,
    required this.available,
    required this.reachable,
  });

  factory PluginFolders.fromJson(Json json) => PluginFolders(
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    help: switch (json['help']) {
      null => null,
      final v => v as String,
    },
    folders: switch (json['folders']) {
      final v? => [for (final e in v as List) PluginFolder.fromJson(e as Json)],
      _ => throw const FormatException('folders'),
    },
    available: switch (json['available']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('available'),
    },
    reachable: switch (json['reachable']) {
      final v? => v as bool,
      _ => throw const FormatException('reachable'),
    },
  );

  final String label;
  final String? help;
  final List<PluginFolder> folders;
  final List<String> available;
  final bool reachable;

  Json toJson() => {
    'label': label,
    if (help != null) 'help': help!,
    'folders': [for (final e in folders) e.toJson()],
    'available': available,
    'reachable': reachable,
  };
}

final class PluginInfo {
  const PluginInfo({
    required this.id,
    required this.name_,
    required this.version,
    required this.description,
    required this.author,
    required this.status,
    this.problem,
    required this.file,
    this.sha256,
    this.permissions,
    this.granted,
    this.settings,
    this.reviewed,
    this.declares,
    this.runs,
    this.blocked,
  });

  factory PluginInfo.fromJson(Json json) => PluginInfo(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    description: switch (json['description']) {
      final v? => v as String,
      _ => throw const FormatException('description'),
    },
    author: switch (json['author']) {
      final v? => v as String,
      _ => throw const FormatException('author'),
    },
    status: switch (json['status']) {
      final v? => PluginStatus.fromJson(v),
      _ => throw const FormatException('status'),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => v as String,
    },
    file: switch (json['file']) {
      final v? => v as String,
      _ => throw const FormatException('file'),
    },
    sha256: switch (json['sha256']) {
      null => null,
      final v => v as String,
    },
    permissions: switch (json['permissions']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    granted: switch (json['granted']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    settings: switch (json['settings']) {
      null => null,
      final v => [for (final e in v as List) SettingInfo.fromJson(e as Json)],
    },
    reviewed: switch (json['reviewed']) {
      null => null,
      final v => v as bool,
    },
    declares: switch (json['declares']) {
      null => null,
      final v => PluginDeclaration.fromJson(v as Json),
    },
    runs: switch (json['runs']) {
      null => null,
      final v => PluginProgram.fromJson(v as Json),
    },
    blocked: switch (json['blocked']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String name_;
  final String version;
  final String description;
  final String author;
  final PluginStatus status;
  final String? problem;
  final String file;
  final String? sha256;
  final List<String>? permissions;
  final List<String>? granted;
  final List<SettingInfo>? settings;
  final bool? reviewed;
  final PluginDeclaration? declares;
  final PluginProgram? runs;
  final String? blocked;

  Json toJson() => {
    'id': id,
    'name': name_,
    'version': version,
    'description': description,
    'author': author,
    'status': status.toJson(),
    if (problem != null) 'problem': problem!,
    'file': file,
    if (sha256 != null) 'sha256': sha256!,
    if (permissions != null) 'permissions': permissions!,
    if (granted != null) 'granted': granted!,
    if (settings != null) 'settings': [for (final e in settings!) e.toJson()],
    if (reviewed != null) 'reviewed': reviewed!,
    if (declares != null) 'declares': declares!.toJson(),
    if (runs != null) 'runs': runs!.toJson(),
    if (blocked != null) 'blocked': blocked!,
  };
}

final class PluginList {
  const PluginList({
    required this.plugins,
    required this.retainedAfterUnload,
    this.developer,
  });

  factory PluginList.fromJson(Json json) => PluginList(
    plugins: switch (json['plugins']) {
      final v? => [for (final e in v as List) PluginInfo.fromJson(e as Json)],
      _ => throw const FormatException('plugins'),
    },
    retainedAfterUnload: switch (json['retainedAfterUnload']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('retainedAfterUnload'),
    },
    developer: switch (json['developer']) {
      null => null,
      final v => PluginDeveloper.fromJson(v as Json),
    },
  );

  final List<PluginInfo> plugins;
  final List<String> retainedAfterUnload;
  final PluginDeveloper? developer;

  Json toJson() => {
    'plugins': [for (final e in plugins) e.toJson()],
    'retainedAfterUnload': retainedAfterUnload,
    if (developer != null) 'developer': developer!.toJson(),
  };
}

final class PluginNeed {
  const PluginNeed({
    required this.id,
    required this.name_,
    required this.state,
    this.problem,
  });

  factory PluginNeed.fromJson(Json json) => PluginNeed(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    state: switch (json['state']) {
      final v? => MarketplaceState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String name_;
  final MarketplaceState state;
  final String? problem;

  Json toJson() => {
    'id': id,
    'name': name_,
    'state': state.toJson(),
    if (problem != null) 'problem': problem!,
  };
}

enum PluginPayer {
  nobody('NOBODY'),
  owner('OWNER'),
  reader('READER');

  const PluginPayer(this.wire);
  final String wire;

  static PluginPayer fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown PluginPayer: $value'),
  );

  String toJson() => wire;
}

final class PluginProblem {
  const PluginProblem({required this.code, required this.detail});

  factory PluginProblem.fromJson(Json json) => PluginProblem(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    detail: switch (json['detail']) {
      final v? => v as String,
      _ => throw const FormatException('detail'),
    },
  );

  final String code;
  final String detail;

  Json toJson() => {'code': code, 'detail': detail};
}

final class PluginProgram {
  const PluginProgram({
    required this.name_,
    required this.version,
    required this.vendor,
    required this.terms,
    required this.sources,
    required this.hosts,
    this.signIn,
    this.notice,
  });

  factory PluginProgram.fromJson(Json json) => PluginProgram(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    vendor: switch (json['vendor']) {
      final v? => v as String,
      _ => throw const FormatException('vendor'),
    },
    terms: switch (json['terms']) {
      final v? => v as String,
      _ => throw const FormatException('terms'),
    },
    sources: switch (json['sources']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('sources'),
    },
    hosts: switch (json['hosts']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('hosts'),
    },
    signIn: switch (json['signIn']) {
      null => null,
      final v => v as String,
    },
    notice: switch (json['notice']) {
      null => null,
      final v => v as String,
    },
  );

  final String name_;
  final String version;
  final String vendor;
  final String terms;
  final List<String> sources;
  final List<String> hosts;
  final String? signIn;
  final String? notice;

  Json toJson() => {
    'name': name_,
    'version': version,
    'vendor': vendor,
    'terms': terms,
    'sources': sources,
    'hosts': hosts,
    if (signIn != null) 'signIn': signIn!,
    if (notice != null) 'notice': notice!,
  };
}

final class PluginPullAccess {
  const PluginPullAccess({
    required this.path,
    this.username,
    required this.secret,
    this.ca,
    this.expiresAt,
  });

  factory PluginPullAccess.fromJson(Json json) => PluginPullAccess(
    path: switch (json['path']) {
      final v? => v as String,
      _ => throw const FormatException('path'),
    },
    username: switch (json['username']) {
      null => null,
      final v => v as String,
    },
    secret: switch (json['secret']) {
      final v? => v as String,
      _ => throw const FormatException('secret'),
    },
    ca: switch (json['ca']) {
      null => null,
      final v => v as String,
    },
    expiresAt: switch (json['expiresAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String path;
  final String? username;
  final String secret;
  final String? ca;
  final int? expiresAt;

  Json toJson() => {
    'path': path,
    if (username != null) 'username': username!,
    'secret': secret,
    if (ca != null) 'ca': ca!,
    if (expiresAt != null) 'expiresAt': expiresAt!,
  };
}

final class PluginRegistry {
  const PluginRegistry({
    required this.id,
    required this.label,
    required this.url,
    required this.keys,
    required this.addedAt,
  });

  factory PluginRegistry.fromJson(Json json) => PluginRegistry(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    url: switch (json['url']) {
      final v? => v as String,
      _ => throw const FormatException('url'),
    },
    keys: switch (json['keys']) {
      final v? => [
        for (final e in v as List) PluginRegistryKey.fromJson(e as Json),
      ],
      _ => throw const FormatException('keys'),
    },
    addedAt: switch (json['addedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('addedAt'),
    },
  );

  final String id;
  final String label;
  final String url;
  final List<PluginRegistryKey> keys;
  final int addedAt;

  Json toJson() => {
    'id': id,
    'label': label,
    'url': url,
    'keys': [for (final e in keys) e.toJson()],
    'addedAt': addedAt,
  };
}

enum PluginRegistryEntryAction {
  install('install'),
  update('update'),
  installed('installed'),
  unavailable('unavailable');

  const PluginRegistryEntryAction(this.wire);
  final String wire;

  static PluginRegistryEntryAction fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown PluginRegistryEntryAction: $value'),
  );

  String toJson() => wire;
}

final class PluginRegistryEntry {
  const PluginRegistryEntry({
    required this.id,
    required this.name_,
    required this.version,
    required this.description,
    required this.publisher,
    required this.permissions,
    required this.newPermissions,
    this.signedBy,
    required this.compatible,
    this.installed,
    required this.action,
    this.problem,
  });

  factory PluginRegistryEntry.fromJson(Json json) => PluginRegistryEntry(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    description: switch (json['description']) {
      final v? => v as String,
      _ => throw const FormatException('description'),
    },
    publisher: switch (json['publisher']) {
      final v? => v as String,
      _ => throw const FormatException('publisher'),
    },
    permissions: switch (json['permissions']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('permissions'),
    },
    newPermissions: switch (json['newPermissions']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('newPermissions'),
    },
    signedBy: switch (json['signedBy']) {
      null => null,
      final v => v as String,
    },
    compatible: switch (json['compatible']) {
      final v? => v as bool,
      _ => throw const FormatException('compatible'),
    },
    installed: switch (json['installed']) {
      null => null,
      final v => v as String,
    },
    action: switch (json['action']) {
      final v? => PluginRegistryEntryAction.fromJson(v),
      _ => throw const FormatException('action'),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String name_;
  final String version;
  final String description;
  final String publisher;
  final List<String> permissions;
  final List<String> newPermissions;
  final String? signedBy;
  final bool compatible;
  final String? installed;
  final PluginRegistryEntryAction action;
  final String? problem;

  Json toJson() => {
    'id': id,
    'name': name_,
    'version': version,
    'description': description,
    'publisher': publisher,
    'permissions': permissions,
    'newPermissions': newPermissions,
    if (signedBy != null) 'signedBy': signedBy!,
    'compatible': compatible,
    if (installed != null) 'installed': installed!,
    'action': action.toJson(),
    if (problem != null) 'problem': problem!,
  };
}

final class PluginRegistryInput {
  const PluginRegistryInput({
    required this.label,
    required this.url,
    required this.publicKeys,
    this.access,
    this.channel,
  });

  factory PluginRegistryInput.fromJson(Json json) => PluginRegistryInput(
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    url: switch (json['url']) {
      final v? => v as String,
      _ => throw const FormatException('url'),
    },
    publicKeys: switch (json['publicKeys']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('publicKeys'),
    },
    access: switch (json['access']) {
      null => null,
      final v => PluginPullAccess.fromJson(v as Json),
    },
    channel: switch (json['channel']) {
      null => null,
      final v => PluginChannel.fromJson(v as Json),
    },
  );

  final String label;
  final String url;
  final List<String> publicKeys;
  final PluginPullAccess? access;
  final PluginChannel? channel;

  Json toJson() => {
    'label': label,
    'url': url,
    'publicKeys': publicKeys,
    if (access != null) 'access': access!.toJson(),
    if (channel != null) 'channel': channel!.toJson(),
  };
}

final class PluginRegistryInstall {
  const PluginRegistryInstall({
    required this.plugin,
    required this.version,
    required this.permissions,
  });

  factory PluginRegistryInstall.fromJson(Json json) => PluginRegistryInstall(
    plugin: switch (json['plugin']) {
      final v? => v as String,
      _ => throw const FormatException('plugin'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    permissions: switch (json['permissions']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('permissions'),
    },
  );

  final String plugin;
  final String version;
  final List<String> permissions;

  Json toJson() => {
    'plugin': plugin,
    'version': version,
    'permissions': permissions,
  };
}

final class PluginRegistryKey {
  const PluginRegistryKey({required this.id, required this.addedAt});

  factory PluginRegistryKey.fromJson(Json json) => PluginRegistryKey(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    addedAt: switch (json['addedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('addedAt'),
    },
  );

  final String id;
  final int addedAt;

  Json toJson() => {'id': id, 'addedAt': addedAt};
}

final class PluginRegistryList {
  const PluginRegistryList({
    required this.registries,
    required this.defaultKeys,
  });

  factory PluginRegistryList.fromJson(Json json) => PluginRegistryList(
    registries: switch (json['registries']) {
      final v? => [
        for (final e in v as List) PluginRegistry.fromJson(e as Json),
      ],
      _ => throw const FormatException('registries'),
    },
    defaultKeys: switch (json['defaultKeys']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('defaultKeys'),
    },
  );

  final List<PluginRegistry> registries;
  final int defaultKeys;

  Json toJson() => {
    'registries': [for (final e in registries) e.toJson()],
    'defaultKeys': defaultKeys,
  };
}

final class PluginRegistryListing {
  const PluginRegistryListing({
    required this.registry,
    this.name_,
    required this.plugins,
  });

  factory PluginRegistryListing.fromJson(Json json) => PluginRegistryListing(
    registry: switch (json['registry']) {
      final v? => PluginRegistry.fromJson(v as Json),
      _ => throw const FormatException('registry'),
    },
    name_: switch (json['name']) {
      null => null,
      final v => v as String,
    },
    plugins: switch (json['plugins']) {
      final v? => [
        for (final e in v as List) PluginRegistryEntry.fromJson(e as Json),
      ],
      _ => throw const FormatException('plugins'),
    },
  );

  final PluginRegistry registry;
  final String? name_;
  final List<PluginRegistryEntry> plugins;

  Json toJson() => {
    'registry': registry.toJson(),
    if (name_ != null) 'name': name_!,
    'plugins': [for (final e in plugins) e.toJson()],
  };
}

enum PluginSignIn {
  none('NONE'),
  ownerKey('OWNER_KEY'),
  reader('READER');

  const PluginSignIn(this.wire);
  final String wire;

  static PluginSignIn fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown PluginSignIn: $value'),
  );

  String toJson() => wire;
}

enum PluginStatus {
  active('ACTIVE'),
  awaitingApproval('AWAITING_APPROVAL'),
  needsSettings('NEEDS_SETTINGS'),
  disabled('DISABLED'),
  failed('FAILED'),
  invalid('INVALID');

  const PluginStatus(this.wire);
  final String wire;

  static PluginStatus fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown PluginStatus: $value'),
  );

  String toJson() => wire;
}

final class PluginUpdate {
  const PluginUpdate({
    this.release,
    required this.kind,
    required this.id,
    required this.name_,
    required this.icon,
    required this.from,
    required this.to,
    this.registry,
    required this.permissions,
    required this.asks,
    this.terms,
    required this.automatic,
    required this.rejected,
    required this.later,
    this.progress,
  });

  factory PluginUpdate.fromJson(Json json) => PluginUpdate(
    release: switch (json['release']) {
      null => null,
      final v => MarketplaceRelease.fromJson(v as Json),
    },
    kind: switch (json['kind']) {
      final v? => PluginUpdateKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    icon: switch (json['icon']) {
      final v? => v as String,
      _ => throw const FormatException('icon'),
    },
    from: switch (json['from']) {
      final v? => v as String,
      _ => throw const FormatException('from'),
    },
    to: switch (json['to']) {
      final v? => v as String,
      _ => throw const FormatException('to'),
    },
    registry: switch (json['registry']) {
      null => null,
      final v => v as String,
    },
    permissions: switch (json['permissions']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('permissions'),
    },
    asks: switch (json['asks']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('asks'),
    },
    terms: switch (json['terms']) {
      null => null,
      final v => v as String,
    },
    automatic: switch (json['automatic']) {
      final v? => v as bool,
      _ => throw const FormatException('automatic'),
    },
    rejected: switch (json['rejected']) {
      final v? => v as bool,
      _ => throw const FormatException('rejected'),
    },
    later: switch (json['later']) {
      final v? => v as bool,
      _ => throw const FormatException('later'),
    },
    progress: switch (json['progress']) {
      null => null,
      final v => MarketplaceProgress.fromJson(v as Json),
    },
  );

  final MarketplaceRelease? release;
  final PluginUpdateKind kind;
  final String id;
  final String name_;
  final String icon;
  final String from;
  final String to;
  final String? registry;
  final List<String> permissions;
  final List<String> asks;
  final String? terms;
  final bool automatic;
  final bool rejected;
  final bool later;
  final MarketplaceProgress? progress;

  Json toJson() => {
    if (release != null) 'release': release!.toJson(),
    'kind': kind.toJson(),
    'id': id,
    'name': name_,
    'icon': icon,
    'from': from,
    'to': to,
    if (registry != null) 'registry': registry!,
    'permissions': permissions,
    'asks': asks,
    if (terms != null) 'terms': terms!,
    'automatic': automatic,
    'rejected': rejected,
    'later': later,
    if (progress != null) 'progress': progress!.toJson(),
  };
}

final class PluginUpdateFailure {
  const PluginUpdateFailure({
    required this.id,
    required this.name_,
    required this.problem,
  });

  factory PluginUpdateFailure.fromJson(Json json) => PluginUpdateFailure(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    problem: switch (json['problem']) {
      final v? => v as String,
      _ => throw const FormatException('problem'),
    },
  );

  final String id;
  final String name_;
  final String problem;

  Json toJson() => {'id': id, 'name': name_, 'problem': problem};
}

enum PluginUpdateKind {
  plugin('PLUGIN'),
  program('PROGRAM');

  const PluginUpdateKind(this.wire);
  final String wire;

  static PluginUpdateKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown PluginUpdateKind: $value'),
  );

  String toJson() => wire;
}

final class PluginUpdateLater {
  const PluginUpdateLater({required this.version});

  factory PluginUpdateLater.fromJson(Json json) => PluginUpdateLater(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
  );

  final String version;

  Json toJson() => {'version': version};
}

final class PluginUpdates {
  const PluginUpdates({
    required this.automatic,
    required this.available,
    required this.recent,
  });

  factory PluginUpdates.fromJson(Json json) => PluginUpdates(
    automatic: switch (json['automatic']) {
      final v? => v as bool,
      _ => throw const FormatException('automatic'),
    },
    available: switch (json['available']) {
      final v? => [for (final e in v as List) PluginUpdate.fromJson(e as Json)],
      _ => throw const FormatException('available'),
    },
    recent: switch (json['recent']) {
      final v? => [for (final e in v as List) PluginChange.fromJson(e as Json)],
      _ => throw const FormatException('recent'),
    },
  );

  final bool automatic;
  final List<PluginUpdate> available;
  final List<PluginChange> recent;

  Json toJson() => {
    'automatic': automatic,
    'available': [for (final e in available) e.toJson()],
    'recent': [for (final e in recent) e.toJson()],
  };
}

final class PluginUpdatesChange {
  const PluginUpdatesChange({required this.automatic});

  factory PluginUpdatesChange.fromJson(Json json) => PluginUpdatesChange(
    automatic: switch (json['automatic']) {
      final v? => v as bool,
      _ => throw const FormatException('automatic'),
    },
  );

  final bool automatic;

  Json toJson() => {'automatic': automatic};
}

final class PluginUpdatesStarted {
  const PluginUpdatesStarted({required this.started, required this.failed});

  factory PluginUpdatesStarted.fromJson(Json json) => PluginUpdatesStarted(
    started: switch (json['started']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('started'),
    },
    failed: switch (json['failed']) {
      final v? => [
        for (final e in v as List) PluginUpdateFailure.fromJson(e as Json),
      ],
      _ => throw const FormatException('failed'),
    },
  );

  final List<String> started;
  final List<PluginUpdateFailure> failed;

  Json toJson() => {
    'started': started,
    'failed': [for (final e in failed) e.toJson()],
  };
}

final class PluginViewOutNode {
  const PluginViewOutNode({required this.type});

  factory PluginViewOutNode.fromJson(Json json) => PluginViewOutNode(
    type: switch (json['type']) {
      final v? => v as String,
      _ => throw const FormatException('type'),
    },
  );

  final String type;

  Json toJson() => {'type': type};
}

final class PluginViewOut {
  const PluginViewOut({
    required this.plugin,
    required this.pluginName,
    required this.view,
    required this.node,
  });

  factory PluginViewOut.fromJson(Json json) => PluginViewOut(
    plugin: switch (json['plugin']) {
      final v? => v as String,
      _ => throw const FormatException('plugin'),
    },
    pluginName: switch (json['pluginName']) {
      final v? => v as String,
      _ => throw const FormatException('pluginName'),
    },
    view: switch (json['view']) {
      final v? => v as String,
      _ => throw const FormatException('view'),
    },
    node: switch (json['node']) {
      final v? => PluginViewOutNode.fromJson(v as Json),
      _ => throw const FormatException('node'),
    },
  );

  final String plugin;
  final String pluginName;
  final String view;
  final PluginViewOutNode node;

  Json toJson() => {
    'plugin': plugin,
    'pluginName': pluginName,
    'view': view,
    'node': node.toJson(),
  };
}

final class PluginViews {
  const PluginViews({required this.views});

  factory PluginViews.fromJson(Json json) => PluginViews(
    views: switch (json['views']) {
      final v? => [
        for (final e in v as List) PluginViewOut.fromJson(e as Json),
      ],
      _ => throw const FormatException('views'),
    },
  );

  final List<PluginViewOut> views;

  Json toJson() => {
    'views': [for (final e in views) e.toJson()],
  };
}

final class PreparedStudy {
  const PreparedStudy({
    this.supportsSaving = false,
    required this.operationId,
    required this.preparationId,
    required this.expiresAt,
    required this.task,
    required this.recipient,
    this.model,
    required this.destination,
    required this.billing,
    this.throughChapter,
    this.excerpts,
    this.includesNoteBody,
    this.needs,
    this.preview,
    this.modelId,
    this.cachedModel,
    this.comparisonAllowed = false,
    this.compareTo,
    this.cost,
    this.confirmation,
  });

  factory PreparedStudy.fromJson(Json json) => PreparedStudy(
    supportsSaving: switch (json['supportsSaving']) {
      null => false,
      final v => v as bool,
    },
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    preparationId: switch (json['preparationId']) {
      final v? => v as String,
      _ => throw const FormatException('preparationId'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
    task: switch (json['task']) {
      final v? => v as String,
      _ => throw const FormatException('task'),
    },
    recipient: switch (json['recipient']) {
      final v? => v as String,
      _ => throw const FormatException('recipient'),
    },
    model: switch (json['model']) {
      null => null,
      final v => v as String,
    },
    destination: switch (json['destination']) {
      final v? => v as String,
      _ => throw const FormatException('destination'),
    },
    billing: switch (json['billing']) {
      final v? => v as String,
      _ => throw const FormatException('billing'),
    },
    throughChapter: switch (json['throughChapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    excerpts: switch (json['excerpts']) {
      null => null,
      final v => (v as num).toInt(),
    },
    includesNoteBody: switch (json['includesNoteBody']) {
      null => null,
      final v => v as bool,
    },
    needs: switch (json['needs']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    preview: switch (json['preview']) {
      null => null,
      final v => StudyPage.fromJson(v as Json),
    },
    modelId: switch (json['modelId']) {
      null => null,
      final v => v as String,
    },
    cachedModel: switch (json['cachedModel']) {
      null => null,
      final v => TrialChoice.fromJson(v as Json),
    },
    comparisonAllowed: switch (json['comparisonAllowed']) {
      null => false,
      final v => v as bool,
    },
    compareTo: switch (json['compareTo']) {
      null => null,
      final v => v as String,
    },
    cost: switch (json['cost']) {
      null => null,
      final v => StudyCost.fromJson(v as Json),
    },
    confirmation: switch (json['confirmation']) {
      null => null,
      final v => v as String,
    },
  );

  final bool supportsSaving;
  final String operationId;
  final String preparationId;
  final int expiresAt;
  final String task;
  final String recipient;
  final String? model;
  final String destination;
  final String billing;
  final int? throughChapter;
  final int? excerpts;
  final bool? includesNoteBody;
  final List<String>? needs;
  final StudyPage? preview;
  final String? modelId;
  final TrialChoice? cachedModel;
  final bool comparisonAllowed;
  final String? compareTo;
  final StudyCost? cost;
  final String? confirmation;

  Json toJson() => {
    'supportsSaving': supportsSaving,
    'operationId': operationId,
    'preparationId': preparationId,
    'expiresAt': expiresAt,
    'task': task,
    'recipient': recipient,
    if (model != null) 'model': model!,
    'destination': destination,
    'billing': billing,
    if (throughChapter != null) 'throughChapter': throughChapter!,
    if (excerpts != null) 'excerpts': excerpts!,
    if (includesNoteBody != null) 'includesNoteBody': includesNoteBody!,
    if (needs != null) 'needs': needs!,
    if (preview != null) 'preview': preview!.toJson(),
    if (modelId != null) 'modelId': modelId!,
    if (cachedModel != null) 'cachedModel': cachedModel!.toJson(),
    'comparisonAllowed': comparisonAllowed,
    if (compareTo != null) 'compareTo': compareTo!,
    if (cost != null) 'cost': cost!.toJson(),
    if (confirmation != null) 'confirmation': confirmation!,
  };
}

final class PrintedStart {
  const PrintedStart({
    required this.title,
    this.number,
    required this.href,
    required this.offset,
    required this.listed,
  });

  factory PrintedStart.fromJson(Json json) => PrintedStart(
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    number: switch (json['number']) {
      null => null,
      final v => (v as num).toInt(),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    listed: switch (json['listed']) {
      final v? => v as bool,
      _ => throw const FormatException('listed'),
    },
  );

  final String title;
  final int? number;
  final String href;
  final int offset;
  final bool listed;

  Json toJson() => {
    'title': title,
    if (number != null) 'number': number!,
    'href': href,
    'offset': offset,
    'listed': listed,
  };
}

final class ProblemCode {
  const ProblemCode({required this.code, required this.count});

  factory ProblemCode.fromJson(Json json) => ProblemCode(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    count: switch (json['count']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('count'),
    },
  );

  final String code;
  final int count;

  Json toJson() => {'code': code, 'count': count};
}

final class ProblemStep {
  const ProblemStep({required this.at, required this.text, required this.code});

  factory ProblemStep.fromJson(Json json) => ProblemStep(
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
  );

  final int at;
  final String text;
  final String code;

  Json toJson() => {'at': at, 'text': text, 'code': code};
}

final class ProviderDescriptor {
  const ProviderDescriptor({
    required this.id,
    required this.kind,
    required this.destination,
    required this.model,
    required this.profile,
    required this.ready,
    required this.tasks,
    this.version,
    this.granted,
    this.canSchedule,
    this.reason,
  });

  factory ProviderDescriptor.fromJson(Json json) => ProviderDescriptor(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => v as Object,
      _ => throw const FormatException('kind'),
    },
    destination: switch (json['destination']) {
      final v? => v as Object,
      _ => throw const FormatException('destination'),
    },
    model: switch (json['model']) {
      final v? => v as String,
      _ => throw const FormatException('model'),
    },
    profile: switch (json['profile']) {
      final v? => v as String,
      _ => throw const FormatException('profile'),
    },
    ready: switch (json['ready']) {
      final v? => v as bool,
      _ => throw const FormatException('ready'),
    },
    tasks: switch (json['tasks']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('tasks'),
    },
    version: switch (json['version']) {
      null => null,
      final v => v as String,
    },
    granted: switch (json['granted']) {
      null => null,
      final v => v as bool,
    },
    canSchedule: switch (json['canSchedule']) {
      null => null,
      final v => v as bool,
    },
    reason: switch (json['reason']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final Object kind;
  final Object destination;
  final String model;
  final String profile;
  final bool ready;
  final List<String> tasks;
  final String? version;
  final bool? granted;
  final bool? canSchedule;
  final String? reason;

  Json toJson() => {
    'id': id,
    'kind': kind,
    'destination': destination,
    'model': model,
    'profile': profile,
    'ready': ready,
    'tasks': tasks,
    if (version != null) 'version': version!,
    if (granted != null) 'granted': granted!,
    if (canSchedule != null) 'canSchedule': canSchedule!,
    if (reason != null) 'reason': reason!,
  };
}

extension type const ProviderId(Object value) {
  factory ProviderId.fromJson(Object? json) => ProviderId(json!);
  Object? toJson() => value;
}

final class PublicationMetadata {
  const PublicationMetadata({
    required this.title,
    required this.creators,
    required this.languages,
    required this.publisher,
  });

  factory PublicationMetadata.fromJson(Json json) => PublicationMetadata(
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    creators: switch (json['creators']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('creators'),
    },
    languages: switch (json['languages']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('languages'),
    },
    publisher: switch (json['publisher']) {
      null => null,
      final v => v as String,
    },
  );

  final String? title;
  final List<String> creators;
  final List<String> languages;
  final String? publisher;

  Json toJson() => {
    'title': title == null ? null : title!,
    'creators': creators,
    'languages': languages,
    'publisher': publisher == null ? null : publisher!,
  };
}

final class PublicationMetadataExport {
  const PublicationMetadataExport({
    required this.format,
    required this.sourceSha256,
    required this.textVersion,
    required this.publication,
  });

  factory PublicationMetadataExport.fromJson(Json json) =>
      PublicationMetadataExport(
        format: switch (json['format']) {
          final v? => v as Object,
          _ => throw const FormatException('format'),
        },
        sourceSha256: switch (json['sourceSha256']) {
          final v? => v as String,
          _ => throw const FormatException('sourceSha256'),
        },
        textVersion: switch (json['textVersion']) {
          final v? => v as String,
          _ => throw const FormatException('textVersion'),
        },
        publication: switch (json['publication']) {
          final v? => PublicationMetadata.fromJson(v as Json),
          _ => throw const FormatException('publication'),
        },
      );

  final Object format;
  final String sourceSha256;
  final String textVersion;
  final PublicationMetadata publication;

  Json toJson() => {
    'format': format,
    'sourceSha256': sourceSha256,
    'textVersion': textVersion,
    'publication': publication.toJson(),
  };
}

final class PushConfig {
  const PushConfig({required this.webPushKey, required this.relay});

  factory PushConfig.fromJson(Json json) => PushConfig(
    webPushKey: switch (json['webPushKey']) {
      final v? => v as String,
      _ => throw const FormatException('webPushKey'),
    },
    relay: switch (json['relay']) {
      final v? => v as bool,
      _ => throw const FormatException('relay'),
    },
  );

  final String webPushKey;
  final bool relay;

  Json toJson() => {'webPushKey': webPushKey, 'relay': relay};
}

enum PushDeviceInputTransport {
  webpush('webpush'),
  unifiedpush('unifiedpush'),
  relay('relay');

  const PushDeviceInputTransport(this.wire);
  final String wire;

  static PushDeviceInputTransport fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown PushDeviceInputTransport: $value'),
  );

  String toJson() => wire;
}

enum PushDeviceInputForm {
  phone('phone'),
  tablet('tablet'),
  computer('computer');

  const PushDeviceInputForm(this.wire);
  final String wire;

  static PushDeviceInputForm fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown PushDeviceInputForm: $value'),
  );

  String toJson() => wire;
}

final class PushDeviceInput {
  const PushDeviceInput({
    required this.name_,
    required this.transport,
    required this.endpoint,
    this.p256dh,
    this.auth,
    this.form,
    this.utcOffsetMinutes,
  });

  factory PushDeviceInput.fromJson(Json json) => PushDeviceInput(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    transport: switch (json['transport']) {
      final v? => PushDeviceInputTransport.fromJson(v),
      _ => throw const FormatException('transport'),
    },
    endpoint: switch (json['endpoint']) {
      final v? => v as String,
      _ => throw const FormatException('endpoint'),
    },
    p256dh: switch (json['p256dh']) {
      null => null,
      final v => v as String,
    },
    auth: switch (json['auth']) {
      null => null,
      final v => v as String,
    },
    form: switch (json['form']) {
      null => null,
      final v => PushDeviceInputForm.fromJson(v),
    },
    utcOffsetMinutes: switch (json['utcOffsetMinutes']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String name_;
  final PushDeviceInputTransport transport;
  final String endpoint;
  final String? p256dh;
  final String? auth;
  final PushDeviceInputForm? form;
  final int? utcOffsetMinutes;

  Json toJson() => {
    'name': name_,
    'transport': transport.toJson(),
    'endpoint': endpoint,
    if (p256dh != null) 'p256dh': p256dh!,
    if (auth != null) 'auth': auth!,
    if (form != null) 'form': form!.toJson(),
    if (utcOffsetMinutes != null) 'utcOffsetMinutes': utcOffsetMinutes!,
  };
}

enum PushMessageKind {
  book('book'),
  books('books'),
  xray('xray'),
  admin('admin'),
  inbox('inbox'),
  test('test');

  const PushMessageKind(this.wire);
  final String wire;

  static PushMessageKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown PushMessageKind: $value'),
  );

  String toJson() => wire;
}

final class PushMessage {
  const PushMessage({
    required this.id,
    required this.kind,
    required this.title,
    required this.body,
    this.book,
    required this.at,
  });

  factory PushMessage.fromJson(Json json) => PushMessage(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => PushMessageKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
  );

  final String id;
  final PushMessageKind kind;
  final String title;
  final String body;
  final String? book;
  final int at;

  Json toJson() => {
    'id': id,
    'kind': kind.toJson(),
    'title': title,
    'body': body,
    if (book != null) 'book': book!,
    'at': at,
  };
}

final class PushTestResult {
  const PushTestResult({required this.sent});

  factory PushTestResult.fromJson(Json json) => PushTestResult(
    sent: switch (json['sent']) {
      final v? => v as bool,
      _ => throw const FormatException('sent'),
    },
  );

  final bool sent;

  Json toJson() => {'sent': sent};
}

final class Reader {
  const Reader({
    required this.id,
    required this.name_,
    required this.role,
    this.permissions,
    this.libraryAvailable,
    this.wordPerchAccount,
    this.username,
    this.finishAccount,
  });

  factory Reader.fromJson(Json json) => Reader(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    role: switch (json['role']) {
      final v? => v as String,
      _ => throw const FormatException('role'),
    },
    permissions: switch (json['permissions']) {
      null => null,
      final v => ReaderPermissions.fromJson(v as Json),
    },
    libraryAvailable: switch (json['libraryAvailable']) {
      null => null,
      final v => v as bool,
    },
    wordPerchAccount: switch (json['wordPerchAccount']) {
      null => null,
      final v => v as bool,
    },
    username: switch (json['username']) {
      null => null,
      final v => v as String,
    },
    finishAccount: switch (json['finishAccount']) {
      null => null,
      final v => v as bool,
    },
  );

  final String id;
  final String name_;
  final String role;
  final ReaderPermissions? permissions;
  final bool? libraryAvailable;
  final bool? wordPerchAccount;
  final String? username;
  final bool? finishAccount;

  Json toJson() => {
    'id': id,
    'name': name_,
    'role': role,
    if (permissions != null) 'permissions': permissions!.toJson(),
    if (libraryAvailable != null) 'libraryAvailable': libraryAvailable!,
    if (wordPerchAccount != null) 'wordPerchAccount': wordPerchAccount!,
    if (username != null) 'username': username!,
    if (finishAccount != null) 'finishAccount': finishAccount!,
  };
}

final class ReaderBookmark {
  const ReaderBookmark({
    required this.id,
    required this.bookId,
    required this.href,
    required this.offset,
    required this.excerpt,
    this.chapter,
    this.chapterTitle,
    required this.createdAt,
  });

  factory ReaderBookmark.fromJson(Json json) => ReaderBookmark(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    bookId: switch (json['bookId']) {
      final v? => v as String,
      _ => throw const FormatException('bookId'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    excerpt: switch (json['excerpt']) {
      final v? => v as String,
      _ => throw const FormatException('excerpt'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapterTitle: switch (json['chapterTitle']) {
      null => null,
      final v => v as String,
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
  );

  final String id;
  final String bookId;
  final String href;
  final int offset;
  final String excerpt;
  final int? chapter;
  final String? chapterTitle;
  final int createdAt;

  Json toJson() => {
    'id': id,
    'bookId': bookId,
    'href': href,
    'offset': offset,
    'excerpt': excerpt,
    if (chapter != null) 'chapter': chapter!,
    if (chapterTitle != null) 'chapterTitle': chapterTitle!,
    'createdAt': createdAt,
  };
}

final class ReaderBookmarkInput {
  const ReaderBookmarkInput({
    required this.href,
    required this.offset,
    required this.excerpt,
  });

  factory ReaderBookmarkInput.fromJson(Json json) => ReaderBookmarkInput(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    excerpt: switch (json['excerpt']) {
      final v? => v as String,
      _ => throw const FormatException('excerpt'),
    },
  );

  final String href;
  final int offset;
  final String excerpt;

  Json toJson() => {'href': href, 'offset': offset, 'excerpt': excerpt};
}

final class ReaderBookmarks {
  const ReaderBookmarks({required this.bookmarks});

  factory ReaderBookmarks.fromJson(Json json) => ReaderBookmarks(
    bookmarks: switch (json['bookmarks']) {
      final v? => [
        for (final e in v as List) ReaderBookmark.fromJson(e as Json),
      ],
      _ => throw const FormatException('bookmarks'),
    },
  );

  final List<ReaderBookmark> bookmarks;

  Json toJson() => {
    'bookmarks': [for (final e in bookmarks) e.toJson()],
  };
}

enum ReaderCapabilitiesReason {
  noLibraryGrants('no_library_grants'),
  downloadDenied('download_denied');

  const ReaderCapabilitiesReason(this.wire);
  final String wire;

  static ReaderCapabilitiesReason fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown ReaderCapabilitiesReason: $value'),
  );

  String toJson() => wire;
}

final class ReaderCapabilities {
  const ReaderCapabilities({
    required this.canBrowse,
    required this.canRead,
    required this.reason,
  });

  factory ReaderCapabilities.fromJson(Json json) => ReaderCapabilities(
    canBrowse: switch (json['canBrowse']) {
      final v? => v as bool,
      _ => throw const FormatException('canBrowse'),
    },
    canRead: switch (json['canRead']) {
      final v? => v as bool,
      _ => throw const FormatException('canRead'),
    },
    reason: switch (json['reason']) {
      null => null,
      final v => ReaderCapabilitiesReason.fromJson(v),
    },
  );

  final bool canBrowse;
  final bool canRead;
  final ReaderCapabilitiesReason? reason;

  Json toJson() => {
    'canBrowse': canBrowse,
    'canRead': canRead,
    'reason': reason == null ? null : reason!.toJson(),
  };
}

final class ReaderData {
  const ReaderData({
    required this.books,
    this.since,
    required this.notes,
    required this.highlights,
    required this.asks,
    required this.askKeepDays,
  });

  factory ReaderData.fromJson(Json json) => ReaderData(
    books: switch (json['books']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('books'),
    },
    since: switch (json['since']) {
      null => null,
      final v => (v as num).toInt(),
    },
    notes: switch (json['notes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('notes'),
    },
    highlights: switch (json['highlights']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('highlights'),
    },
    asks: switch (json['asks']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('asks'),
    },
    askKeepDays: switch (json['askKeepDays']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('askKeepDays'),
    },
  );

  final int books;
  final int? since;
  final int notes;
  final int highlights;
  final int asks;
  final int askKeepDays;

  Json toJson() => {
    'books': books,
    if (since != null) 'since': since!,
    'notes': notes,
    'highlights': highlights,
    'asks': asks,
    'askKeepDays': askKeepDays,
  };
}

final class ReaderDiagnostics {
  const ReaderDiagnostics({
    required this.development,
    required this.everydayRecords,
    required this.developmentRecords,
    this.oldest,
  });

  factory ReaderDiagnostics.fromJson(Json json) => ReaderDiagnostics(
    development: switch (json['development']) {
      final v? => DevelopmentMode.fromJson(v as Json),
      _ => throw const FormatException('development'),
    },
    everydayRecords: switch (json['everydayRecords']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('everydayRecords'),
    },
    developmentRecords: switch (json['developmentRecords']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('developmentRecords'),
    },
    oldest: switch (json['oldest']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final DevelopmentMode development;
  final int everydayRecords;
  final int developmentRecords;
  final int? oldest;

  Json toJson() => {
    'development': development.toJson(),
    'everydayRecords': everydayRecords,
    'developmentRecords': developmentRecords,
    if (oldest != null) 'oldest': oldest!,
  };
}

enum ReaderFontFormat {
  ttf('ttf'),
  otf('otf'),
  woff('woff'),
  woff2('woff2');

  const ReaderFontFormat(this.wire);
  final String wire;

  static ReaderFontFormat fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ReaderFontFormat: $value'),
  );

  String toJson() => wire;
}

final class ReaderFont {
  const ReaderFont({
    required this.id,
    required this.family,
    required this.style,
    this.weight,
    this.italic,
    this.variable,
    required this.format,
    required this.fileName,
    this.scripts,
    required this.size,
    required this.sha256,
    required this.createdAt,
  });

  factory ReaderFont.fromJson(Json json) => ReaderFont(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    family: switch (json['family']) {
      final v? => v as String,
      _ => throw const FormatException('family'),
    },
    style: switch (json['style']) {
      final v? => v as String,
      _ => throw const FormatException('style'),
    },
    weight: switch (json['weight']) {
      null => null,
      final v => (v as num).toInt(),
    },
    italic: switch (json['italic']) {
      null => null,
      final v => v as bool,
    },
    variable: switch (json['variable']) {
      null => null,
      final v => v as bool,
    },
    format: switch (json['format']) {
      final v? => ReaderFontFormat.fromJson(v),
      _ => throw const FormatException('format'),
    },
    fileName: switch (json['fileName']) {
      final v? => v as String,
      _ => throw const FormatException('fileName'),
    },
    scripts: switch (json['scripts']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    size: switch (json['size']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('size'),
    },
    sha256: switch (json['sha256']) {
      final v? => v as String,
      _ => throw const FormatException('sha256'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
  );

  final String id;
  final String family;
  final String style;
  final int? weight;
  final bool? italic;
  final bool? variable;
  final ReaderFontFormat format;
  final String fileName;
  final List<String>? scripts;
  final int size;
  final String sha256;
  final int createdAt;

  Json toJson() => {
    'id': id,
    'family': family,
    'style': style,
    if (weight != null) 'weight': weight!,
    if (italic != null) 'italic': italic!,
    if (variable != null) 'variable': variable!,
    'format': format.toJson(),
    'fileName': fileName,
    if (scripts != null) 'scripts': scripts!,
    'size': size,
    'sha256': sha256,
    'createdAt': createdAt,
  };
}

final class ReaderFonts {
  const ReaderFonts({
    this.fonts,
    this.maxFileBytes,
    this.maxFonts,
    this.maxTotalBytes,
  });

  factory ReaderFonts.fromJson(Json json) => ReaderFonts(
    fonts: switch (json['fonts']) {
      null => null,
      final v => [for (final e in v as List) ReaderFont.fromJson(e as Json)],
    },
    maxFileBytes: switch (json['maxFileBytes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    maxFonts: switch (json['maxFonts']) {
      null => null,
      final v => (v as num).toInt(),
    },
    maxTotalBytes: switch (json['maxTotalBytes']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final List<ReaderFont>? fonts;
  final int? maxFileBytes;
  final int? maxFonts;
  final int? maxTotalBytes;

  Json toJson() => {
    if (fonts != null) 'fonts': [for (final e in fonts!) e.toJson()],
    if (maxFileBytes != null) 'maxFileBytes': maxFileBytes!,
    if (maxFonts != null) 'maxFonts': maxFonts!,
    if (maxTotalBytes != null) 'maxTotalBytes': maxTotalBytes!,
  };
}

final class ReaderInvitation {
  const ReaderInvitation({
    required this.code,
    required this.expiresAt,
    this.username,
  });

  factory ReaderInvitation.fromJson(Json json) => ReaderInvitation(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
    username: switch (json['username']) {
      null => null,
      final v => v as String,
    },
  );

  final String code;
  final int expiresAt;
  final String? username;

  Json toJson() => {
    'code': code,
    'expiresAt': expiresAt,
    if (username != null) 'username': username!,
  };
}

final class ReaderNote {
  const ReaderNote({
    required this.id,
    required this.bookId,
    required this.href,
    required this.start,
    required this.end,
    required this.quote,
    required this.body,
    this.chapter,
    required this.createdAt,
    required this.updatedAt,
    this.placement,
    this.revision,
    this.author,
  });

  factory ReaderNote.fromJson(Json json) => ReaderNote(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    bookId: switch (json['bookId']) {
      final v? => v as String,
      _ => throw const FormatException('bookId'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    updatedAt: switch (json['updatedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('updatedAt'),
    },
    placement: switch (json['placement']) {
      null => null,
      final v => v as String,
    },
    revision: switch (json['revision']) {
      null => null,
      final v => (v as num).toInt(),
    },
    author: switch (json['author']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String bookId;
  final String href;
  final int start;
  final int end;
  final String quote;
  final String body;
  final int? chapter;
  final int createdAt;
  final int updatedAt;
  final String? placement;
  final int? revision;
  final String? author;

  Json toJson() => {
    'id': id,
    'bookId': bookId,
    'href': href,
    'start': start,
    'end': end,
    'quote': quote,
    'body': body,
    if (chapter != null) 'chapter': chapter!,
    'createdAt': createdAt,
    'updatedAt': updatedAt,
    if (placement != null) 'placement': placement!,
    if (revision != null) 'revision': revision!,
    if (author != null) 'author': author!,
  };
}

final class ReaderNoteChange {
  const ReaderNoteChange({required this.body, this.expectedRevision});

  factory ReaderNoteChange.fromJson(Json json) => ReaderNoteChange(
    body: switch (json['body']) {
      final v? => v as String,
      _ => throw const FormatException('body'),
    },
    expectedRevision: switch (json['expectedRevision']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String body;
  final int? expectedRevision;

  Json toJson() => {
    'body': body,
    if (expectedRevision != null) 'expectedRevision': expectedRevision!,
  };
}

final class ReaderNoteInput {
  const ReaderNoteInput({
    required this.href,
    required this.start,
    required this.end,
    required this.quote,
    this.body,
    this.chapter,
    this.id,
  });

  factory ReaderNoteInput.fromJson(Json json) => ReaderNoteInput(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    body: switch (json['body']) {
      null => null,
      final v => v as String,
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    id: switch (json['id']) {
      null => null,
      final v => v as String,
    },
  );

  final String href;
  final int start;
  final int end;
  final String quote;
  final String? body;
  final int? chapter;
  final String? id;

  Json toJson() => {
    'href': href,
    'start': start,
    'end': end,
    'quote': quote,
    if (body != null) 'body': body!,
    if (chapter != null) 'chapter': chapter!,
    if (id != null) 'id': id!,
  };
}

final class ReaderNotes {
  const ReaderNotes({this.forms, required this.notes});

  factory ReaderNotes.fromJson(Json json) => ReaderNotes(
    forms: switch (json['forms']) {
      null => null,
      final v => {
        for (final e in (v as Map).entries)
          e.key as String: [for (final e in e.value as List) e as String],
      },
    },
    notes: switch (json['notes']) {
      final v? => [for (final e in v as List) ReaderNote.fromJson(e as Json)],
      _ => throw const FormatException('notes'),
    },
  );

  final Map<String, List<String>>? forms;
  final List<ReaderNote> notes;

  Json toJson() => {
    if (forms != null) 'forms': forms!,
    'notes': [for (final e in notes) e.toJson()],
  };
}

final class ReaderPermissions {
  const ReaderPermissions({
    this.libraries,
    this.download = true,
    this.upload = true,
    this.metadata = true,
    this.intelligence = true,
    this.dailyRequests,
    this.monthlyRequests,
  });

  factory ReaderPermissions.fromJson(Json json) => ReaderPermissions(
    libraries: switch (json['libraries']) {
      null => null,
      final v => [for (final e in v as List) ProviderId.fromJson(e)],
    },
    download: switch (json['download']) {
      null => true,
      final v => v as bool,
    },
    upload: switch (json['upload']) {
      null => true,
      final v => v as bool,
    },
    metadata: switch (json['metadata']) {
      null => true,
      final v => v as bool,
    },
    intelligence: switch (json['intelligence']) {
      null => true,
      final v => v as bool,
    },
    dailyRequests: switch (json['dailyRequests']) {
      null => null,
      final v => (v as num).toInt(),
    },
    monthlyRequests: switch (json['monthlyRequests']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final List<ProviderId>? libraries;
  final bool download;
  final bool upload;
  final bool metadata;
  final bool intelligence;
  final int? dailyRequests;
  final int? monthlyRequests;

  Json toJson() => {
    if (libraries != null)
      'libraries': [for (final e in libraries!) e.toJson()],
    'download': download,
    'upload': upload,
    'metadata': metadata,
    'intelligence': intelligence,
    if (dailyRequests != null) 'dailyRequests': dailyRequests!,
    if (monthlyRequests != null) 'monthlyRequests': monthlyRequests!,
  };
}

final class ReaderPermissionsPageLibrariesItem {
  const ReaderPermissionsPageLibrariesItem({
    required this.id,
    required this.name_,
  });

  factory ReaderPermissionsPageLibrariesItem.fromJson(Json json) =>
      ReaderPermissionsPageLibrariesItem(
        id: switch (json['id']) {
          final v? => ProviderId.fromJson(v),
          _ => throw const FormatException('id'),
        },
        name_: switch (json['name']) {
          final v? => v as String,
          _ => throw const FormatException('name'),
        },
      );

  final ProviderId id;
  final String name_;

  Json toJson() => {'id': id.toJson(), 'name': name_};
}

enum ReaderPermissionsPageSetBy {
  owner('owner'),
  groups('groups');

  const ReaderPermissionsPageSetBy(this.wire);
  final String wire;

  static ReaderPermissionsPageSetBy fromJson(Object? value) =>
      values.firstWhere(
        (v) => v.wire == value,
        orElse: () =>
            throw FormatException('Unknown ReaderPermissionsPageSetBy: $value'),
      );

  String toJson() => wire;
}

final class ReaderPermissionsPage {
  const ReaderPermissionsPage({
    required this.reader,
    required this.name_,
    required this.permissions,
    required this.libraries,
    this.librariesAvailable,
    this.oidcLinked,
    this.wordPerchAccount,
    this.setBy,
    this.groups,
    this.usage,
  });

  factory ReaderPermissionsPage.fromJson(Json json) => ReaderPermissionsPage(
    reader: switch (json['reader']) {
      final v? => v as String,
      _ => throw const FormatException('reader'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    permissions: switch (json['permissions']) {
      final v? => ReaderPermissions.fromJson(v as Json),
      _ => throw const FormatException('permissions'),
    },
    libraries: switch (json['libraries']) {
      final v? => [
        for (final e in v as List)
          ReaderPermissionsPageLibrariesItem.fromJson(e as Json),
      ],
      _ => throw const FormatException('libraries'),
    },
    librariesAvailable: switch (json['librariesAvailable']) {
      null => null,
      final v => v as bool,
    },
    oidcLinked: switch (json['oidcLinked']) {
      null => null,
      final v => v as bool,
    },
    wordPerchAccount: switch (json['wordPerchAccount']) {
      null => null,
      final v => v as bool,
    },
    setBy: switch (json['setBy']) {
      null => null,
      final v => ReaderPermissionsPageSetBy.fromJson(v),
    },
    groups: switch (json['groups']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    usage: switch (json['usage']) {
      null => null,
      final v => UsageSummary.fromJson(v as Json),
    },
  );

  final String reader;
  final String name_;
  final ReaderPermissions permissions;
  final List<ReaderPermissionsPageLibrariesItem> libraries;
  final bool? librariesAvailable;
  final bool? oidcLinked;
  final bool? wordPerchAccount;
  final ReaderPermissionsPageSetBy? setBy;
  final List<String>? groups;
  final UsageSummary? usage;

  Json toJson() => {
    'reader': reader,
    'name': name_,
    'permissions': permissions.toJson(),
    'libraries': [for (final e in libraries) e.toJson()],
    if (librariesAvailable != null) 'librariesAvailable': librariesAvailable!,
    if (oidcLinked != null) 'oidcLinked': oidcLinked!,
    if (wordPerchAccount != null) 'wordPerchAccount': wordPerchAccount!,
    if (setBy != null) 'setBy': setBy!.toJson(),
    if (groups != null) 'groups': groups!,
    if (usage != null) 'usage': usage!.toJson(),
  };
}

final class ReaderPlugin {
  const ReaderPlugin({
    required this.id,
    required this.name_,
    required this.version,
    required this.description,
    required this.publisher,
    required this.permissions,
    required this.on,
  });

  factory ReaderPlugin.fromJson(Json json) => ReaderPlugin(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    description: switch (json['description']) {
      final v? => v as String,
      _ => throw const FormatException('description'),
    },
    publisher: switch (json['publisher']) {
      final v? => v as String,
      _ => throw const FormatException('publisher'),
    },
    permissions: switch (json['permissions']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('permissions'),
    },
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
  );

  final String id;
  final String name_;
  final String version;
  final String description;
  final String publisher;
  final List<String> permissions;
  final bool on;

  Json toJson() => {
    'id': id,
    'name': name_,
    'version': version,
    'description': description,
    'publisher': publisher,
    'permissions': permissions,
    'on': on,
  };
}

final class ReaderPluginChange {
  const ReaderPluginChange({required this.on});

  factory ReaderPluginChange.fromJson(Json json) => ReaderPluginChange(
    on: switch (json['on']) {
      final v? => v as bool,
      _ => throw const FormatException('on'),
    },
  );

  final bool on;

  Json toJson() => {'on': on};
}

final class ReaderPlugins {
  const ReaderPlugins({required this.plugins});

  factory ReaderPlugins.fromJson(Json json) => ReaderPlugins(
    plugins: switch (json['plugins']) {
      final v? => [for (final e in v as List) ReaderPlugin.fromJson(e as Json)],
      _ => throw const FormatException('plugins'),
    },
  );

  final List<ReaderPlugin> plugins;

  Json toJson() => {
    'plugins': [for (final e in plugins) e.toJson()],
  };
}

final class ReaderPreferences {
  const ReaderPreferences({required this.values_});

  factory ReaderPreferences.fromJson(Json json) => ReaderPreferences(
    values_: switch (json['values']) {
      final v? => {
        for (final e in (v as Map).entries) e.key as String: e.value as String,
      },
      _ => throw const FormatException('values'),
    },
  );

  final Map<String, String> values_;

  Json toJson() => {'values': values_};
}

final class ReaderPreferencesChange {
  const ReaderPreferencesChange({required this.values_});

  factory ReaderPreferencesChange.fromJson(Json json) =>
      ReaderPreferencesChange(
        values_: switch (json['values']) {
          final v? => {
            for (final e in (v as Map).entries)
              e.key as String: e.value as String,
          },
          _ => throw const FormatException('values'),
        },
      );

  final Map<String, String> values_;

  Json toJson() => {'values': values_};
}

enum ReaderShelfKind {
  collection('collection'),
  smart('smart');

  const ReaderShelfKind(this.wire);
  final String wire;

  static ReaderShelfKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ReaderShelfKind: $value'),
  );

  String toJson() => wire;
}

enum ReaderShelfSort {
  added('added'),
  title('title'),
  author('author'),
  manual('manual');

  const ReaderShelfSort(this.wire);
  final String wire;

  static ReaderShelfSort fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ReaderShelfSort: $value'),
  );

  String toJson() => wire;
}

final class ReaderShelf {
  const ReaderShelf({
    required this.id,
    required this.kind,
    required this.name_,
    this.description,
    this.rules,
    this.sort,
    this.shared,
    this.home,
    this.books,
    this.mine,
    this.owner,
    this.holds,
    this.updatedAt,
    this.covers,
  });

  factory ReaderShelf.fromJson(Json json) => ReaderShelf(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => ReaderShelfKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    description: switch (json['description']) {
      null => null,
      final v => v as String,
    },
    rules: switch (json['rules']) {
      null => null,
      final v => ShelfRules.fromJson(v as Json),
    },
    sort: switch (json['sort']) {
      null => null,
      final v => ReaderShelfSort.fromJson(v),
    },
    shared: switch (json['shared']) {
      null => null,
      final v => v as bool,
    },
    home: switch (json['home']) {
      null => null,
      final v => v as bool,
    },
    books: switch (json['books']) {
      null => null,
      final v => (v as num).toInt(),
    },
    mine: switch (json['mine']) {
      null => null,
      final v => v as bool,
    },
    owner: switch (json['owner']) {
      null => null,
      final v => v as String,
    },
    holds: switch (json['holds']) {
      null => null,
      final v => v as bool,
    },
    updatedAt: switch (json['updatedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    covers: switch (json['covers']) {
      null => null,
      final v => [for (final e in v as List) CoverBook.fromJson(e as Json)],
    },
  );

  final String id;
  final ReaderShelfKind kind;
  final String name_;
  final String? description;
  final ShelfRules? rules;
  final ReaderShelfSort? sort;
  final bool? shared;
  final bool? home;
  final int? books;
  final bool? mine;
  final String? owner;
  final bool? holds;
  final int? updatedAt;
  final List<CoverBook>? covers;

  Json toJson() => {
    'id': id,
    'kind': kind.toJson(),
    'name': name_,
    if (description != null) 'description': description!,
    if (rules != null) 'rules': rules!.toJson(),
    if (sort != null) 'sort': sort!.toJson(),
    if (shared != null) 'shared': shared!,
    if (home != null) 'home': home!,
    if (books != null) 'books': books!,
    if (mine != null) 'mine': mine!,
    if (owner != null) 'owner': owner!,
    if (holds != null) 'holds': holds!,
    if (updatedAt != null) 'updatedAt': updatedAt!,
    if (covers != null) 'covers': [for (final e in covers!) e.toJson()],
  };
}

final class ReaderShelves {
  const ReaderShelves({
    this.mine,
    this.shared,
    this.maxShelves,
    this.maxBooks,
    this.libraries,
  });

  factory ReaderShelves.fromJson(Json json) => ReaderShelves(
    mine: switch (json['mine']) {
      null => null,
      final v => [for (final e in v as List) ReaderShelf.fromJson(e as Json)],
    },
    shared: switch (json['shared']) {
      null => null,
      final v => [for (final e in v as List) ReaderShelf.fromJson(e as Json)],
    },
    maxShelves: switch (json['maxShelves']) {
      null => null,
      final v => (v as num).toInt(),
    },
    maxBooks: switch (json['maxBooks']) {
      null => null,
      final v => (v as num).toInt(),
    },
    libraries: switch (json['libraries']) {
      null => null,
      final v => [for (final e in v as List) ShelfLibrary.fromJson(e as Json)],
    },
  );

  final List<ReaderShelf>? mine;
  final List<ReaderShelf>? shared;
  final int? maxShelves;
  final int? maxBooks;
  final List<ShelfLibrary>? libraries;

  Json toJson() => {
    if (mine != null) 'mine': [for (final e in mine!) e.toJson()],
    if (shared != null) 'shared': [for (final e in shared!) e.toJson()],
    if (maxShelves != null) 'maxShelves': maxShelves!,
    if (maxBooks != null) 'maxBooks': maxBooks!,
    if (libraries != null)
      'libraries': [for (final e in libraries!) e.toJson()],
  };
}

final class ReaderSignInLinked {
  const ReaderSignInLinked({required this.linkedAt, this.signedInAt});

  factory ReaderSignInLinked.fromJson(Json json) => ReaderSignInLinked(
    linkedAt: switch (json['linkedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('linkedAt'),
    },
    signedInAt: switch (json['signedInAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int linkedAt;
  final int? signedInAt;

  Json toJson() => {
    'linkedAt': linkedAt,
    if (signedInAt != null) 'signedInAt': signedInAt!,
  };
}

final class ReaderSignIn {
  const ReaderSignIn({this.kavita, this.oidc, this.linked});

  factory ReaderSignIn.fromJson(Json json) => ReaderSignIn(
    kavita: switch (json['kavita']) {
      null => null,
      final v => v as bool,
    },
    oidc: switch (json['oidc']) {
      null => null,
      final v => OidcMethod.fromJson(v as Json),
    },
    linked: switch (json['linked']) {
      null => null,
      final v => ReaderSignInLinked.fromJson(v as Json),
    },
  );

  final bool? kavita;
  final OidcMethod? oidc;
  final ReaderSignInLinked? linked;

  Json toJson() => {
    if (kavita != null) 'kavita': kavita!,
    if (oidc != null) 'oidc': oidc!.toJson(),
    if (linked != null) 'linked': linked!.toJson(),
  };
}

final class ReaderUsage {
  const ReaderUsage({
    required this.reader,
    required this.name_,
    required this.usage,
  });

  factory ReaderUsage.fromJson(Json json) => ReaderUsage(
    reader: switch (json['reader']) {
      final v? => v as String,
      _ => throw const FormatException('reader'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    usage: switch (json['usage']) {
      final v? => UsageSummary.fromJson(v as Json),
      _ => throw const FormatException('usage'),
    },
  );

  final String reader;
  final String name_;
  final UsageSummary usage;

  Json toJson() => {'reader': reader, 'name': name_, 'usage': usage.toJson()};
}

final class ReadingAck {
  const ReadingAck({
    required this.sequence,
    required this.end,
    required this.expiresAt,
  });

  factory ReadingAck.fromJson(Json json) => ReadingAck(
    sequence: switch (json['sequence']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('sequence'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
  );

  final int sequence;
  final int end;
  final int expiresAt;

  Json toJson() => {'sequence': sequence, 'end': end, 'expiresAt': expiresAt};
}

final class ReadingAppCreated {
  const ReadingAppCreated({required this.password, required this.secret});

  factory ReadingAppCreated.fromJson(Json json) => ReadingAppCreated(
    password: switch (json['password']) {
      final v? => ReadingAppPassword.fromJson(v as Json),
      _ => throw const FormatException('password'),
    },
    secret: switch (json['secret']) {
      final v? => v as String,
      _ => throw const FormatException('secret'),
    },
  );

  final ReadingAppPassword password;
  final String secret;

  Json toJson() => {'password': password.toJson(), 'secret': secret};
}

final class ReadingAppDownload {
  const ReadingAppDownload({
    required this.bookId,
    required this.title,
    required this.downloadedAt,
  });

  factory ReadingAppDownload.fromJson(Json json) => ReadingAppDownload(
    bookId: switch (json['bookId']) {
      final v? => v as String,
      _ => throw const FormatException('bookId'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    downloadedAt: switch (json['downloadedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('downloadedAt'),
    },
  );

  final String bookId;
  final String title;
  final int downloadedAt;

  Json toJson() => {
    'bookId': bookId,
    'title': title,
    'downloadedAt': downloadedAt,
  };
}

final class ReadingAppInput {
  const ReadingAppInput({required this.label});

  factory ReadingAppInput.fromJson(Json json) => ReadingAppInput(
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
  );

  final String label;

  Json toJson() => {'label': label};
}

final class ReadingAppList {
  const ReadingAppList({required this.passwords});

  factory ReadingAppList.fromJson(Json json) => ReadingAppList(
    passwords: switch (json['passwords']) {
      final v? => [
        for (final e in v as List) ReadingAppPassword.fromJson(e as Json),
      ],
      _ => throw const FormatException('passwords'),
    },
  );

  final List<ReadingAppPassword> passwords;

  Json toJson() => {
    'passwords': [for (final e in passwords) e.toJson()],
  };
}

final class ReadingAppPassword {
  const ReadingAppPassword({
    required this.id,
    required this.label,
    required this.login,
    required this.createdAt,
    this.lastUsedAt,
    this.revokedAt,
    this.downloads = 0,
    this.recent,
  });

  factory ReadingAppPassword.fromJson(Json json) => ReadingAppPassword(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    login: switch (json['login']) {
      final v? => v as String,
      _ => throw const FormatException('login'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    lastUsedAt: switch (json['lastUsedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    revokedAt: switch (json['revokedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    downloads: switch (json['downloads']) {
      null => 0,
      final v => (v as num).toInt(),
    },
    recent: switch (json['recent']) {
      null => null,
      final v => [
        for (final e in v as List) ReadingAppDownload.fromJson(e as Json),
      ],
    },
  );

  final String id;
  final String label;
  final String login;
  final int createdAt;
  final int? lastUsedAt;
  final int? revokedAt;
  final int downloads;
  final List<ReadingAppDownload>? recent;

  Json toJson() => {
    'id': id,
    'label': label,
    'login': login,
    'createdAt': createdAt,
    if (lastUsedAt != null) 'lastUsedAt': lastUsedAt!,
    if (revokedAt != null) 'revokedAt': revokedAt!,
    'downloads': downloads,
    if (recent != null) 'recent': [for (final e in recent!) e.toJson()],
  };
}

final class ReadingBatch {
  const ReadingBatch({
    required this.epoch,
    required this.sequence,
    required this.end,
    required this.operationId,
  });

  factory ReadingBatch.fromJson(Json json) => ReadingBatch(
    epoch: switch (json['epoch']) {
      final v? => v as String,
      _ => throw const FormatException('epoch'),
    },
    sequence: switch (json['sequence']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('sequence'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
  );

  final String epoch;
  final int sequence;
  final int end;
  final String operationId;

  Json toJson() => {
    'epoch': epoch,
    'sequence': sequence,
    'end': end,
    'operationId': operationId,
  };
}

enum ReadingCopyLayout {
  pdf('pdf'),
  pdfScan('pdf-scan'),
  comic('comic');

  const ReadingCopyLayout(this.wire);
  final String wire;

  static ReadingCopyLayout fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ReadingCopyLayout: $value'),
  );

  String toJson() => wire;
}

enum ReadingCopyPlaceNotice {
  anotherEdition('another_edition');

  const ReadingCopyPlaceNotice(this.wire);
  final String wire;

  static ReadingCopyPlaceNotice fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown ReadingCopyPlaceNotice: $value'),
  );

  String toJson() => wire;
}

final class ReadingCopy {
  const ReadingCopy({
    required this.editionId,
    required this.title,
    required this.sourceSha256,
    required this.textVersion,
    this.layout,
    this.placeNotice,
  });

  factory ReadingCopy.fromJson(Json json) => ReadingCopy(
    editionId: switch (json['editionId']) {
      final v? => v as String,
      _ => throw const FormatException('editionId'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    sourceSha256: switch (json['sourceSha256']) {
      final v? => v as String,
      _ => throw const FormatException('sourceSha256'),
    },
    textVersion: switch (json['textVersion']) {
      final v? => v as String,
      _ => throw const FormatException('textVersion'),
    },
    layout: switch (json['layout']) {
      null => null,
      final v => ReadingCopyLayout.fromJson(v),
    },
    placeNotice: switch (json['placeNotice']) {
      null => null,
      final v => ReadingCopyPlaceNotice.fromJson(v),
    },
  );

  final String editionId;
  final String title;
  final String sourceSha256;
  final String textVersion;
  final ReadingCopyLayout? layout;
  final ReadingCopyPlaceNotice? placeNotice;

  Json toJson() => {
    'editionId': editionId,
    'title': title,
    'sourceSha256': sourceSha256,
    'textVersion': textVersion,
    if (layout != null) 'layout': layout!.toJson(),
    if (placeNotice != null) 'placeNotice': placeNotice!.toJson(),
  };
}

final class ReadingDay {
  const ReadingDay({
    required this.day,
    required this.minutes,
    this.chapters,
    this.finished,
  });

  factory ReadingDay.fromJson(Json json) => ReadingDay(
    day: switch (json['day']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('day'),
    },
    minutes: switch (json['minutes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('minutes'),
    },
    chapters: switch (json['chapters']) {
      null => null,
      final v => (v as num).toInt(),
    },
    finished: switch (json['finished']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int day;
  final int minutes;
  final int? chapters;
  final int? finished;

  Json toJson() => {
    'day': day,
    'minutes': minutes,
    if (chapters != null) 'chapters': chapters!,
    if (finished != null) 'finished': finished!,
  };
}

final class ReadingEvidenceRangesItem {
  const ReadingEvidenceRangesItem({
    required this.href,
    required this.start,
    required this.end,
  });

  factory ReadingEvidenceRangesItem.fromJson(Json json) =>
      ReadingEvidenceRangesItem(
        href: switch (json['href']) {
          final v? => v as String,
          _ => throw const FormatException('href'),
        },
        start: switch (json['start']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('start'),
        },
        end: switch (json['end']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('end'),
        },
      );

  final String href;
  final int start;
  final int end;

  Json toJson() => {'href': href, 'start': start, 'end': end};
}

final class ReadingEvidence {
  const ReadingEvidence({required this.ranges});

  factory ReadingEvidence.fromJson(Json json) => ReadingEvidence(
    ranges: switch (json['ranges']) {
      final v? => [
        for (final e in v as List)
          ReadingEvidenceRangesItem.fromJson(e as Json),
      ],
      _ => throw const FormatException('ranges'),
    },
  );

  final List<ReadingEvidenceRangesItem> ranges;

  Json toJson() => {
    'ranges': [for (final e in ranges) e.toJson()],
  };
}

final class ReadingGoals {
  const ReadingGoals({this.booksPerYear, this.minutesPerDay, this.revision});

  factory ReadingGoals.fromJson(Json json) => ReadingGoals(
    booksPerYear: switch (json['booksPerYear']) {
      null => null,
      final v => (v as num).toInt(),
    },
    minutesPerDay: switch (json['minutesPerDay']) {
      null => null,
      final v => (v as num).toInt(),
    },
    revision: switch (json['revision']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int? booksPerYear;
  final int? minutesPerDay;
  final int? revision;

  Json toJson() => {
    if (booksPerYear != null) 'booksPerYear': booksPerYear!,
    if (minutesPerDay != null) 'minutesPerDay': minutesPerDay!,
    if (revision != null) 'revision': revision!,
  };
}

final class ReadingListAdd {
  const ReadingListAdd({this.listId, this.title});

  factory ReadingListAdd.fromJson(Json json) => ReadingListAdd(
    listId: switch (json['listId']) {
      null => null,
      final v => ProviderId.fromJson(v),
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
  );

  final ProviderId? listId;
  final String? title;

  Json toJson() => {
    if (listId != null) 'listId': listId!.toJson(),
    if (title != null) 'title': title!,
  };
}

final class ReadingListDetail {
  const ReadingListDetail({
    required this.id,
    required this.title,
    required this.books,
  });

  factory ReadingListDetail.fromJson(Json json) => ReadingListDetail(
    id: switch (json['id']) {
      final v? => ProviderId.fromJson(v),
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    books: switch (json['books']) {
      final v? => [for (final e in v as List) ShelfBook.fromJson(e as Json)],
      _ => throw const FormatException('books'),
    },
  );

  final ProviderId id;
  final String title;
  final List<ShelfBook> books;

  Json toJson() => {
    'id': id.toJson(),
    'title': title,
    'books': [for (final e in books) e.toJson()],
  };
}

final class ReadingListSummary {
  const ReadingListSummary({
    required this.id,
    required this.title,
    required this.count,
    this.promoted,
    this.has,
  });

  factory ReadingListSummary.fromJson(Json json) => ReadingListSummary(
    id: switch (json['id']) {
      final v? => ProviderId.fromJson(v),
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    count: switch (json['count']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('count'),
    },
    promoted: switch (json['promoted']) {
      null => null,
      final v => v as bool,
    },
    has: switch (json['has']) {
      null => null,
      final v => v as bool,
    },
  );

  final ProviderId id;
  final String title;
  final int count;
  final bool? promoted;
  final bool? has;

  Json toJson() => {
    'id': id.toJson(),
    'title': title,
    'count': count,
    if (promoted != null) 'promoted': promoted!,
    if (has != null) 'has': has!,
  };
}

final class ReadingLists {
  const ReadingLists({required this.lists});

  factory ReadingLists.fromJson(Json json) => ReadingLists(
    lists: switch (json['lists']) {
      final v? => [
        for (final e in v as List) ReadingListSummary.fromJson(e as Json),
      ],
      _ => throw const FormatException('lists'),
    },
  );

  final List<ReadingListSummary> lists;

  Json toJson() => {
    'lists': [for (final e in lists) e.toJson()],
  };
}

final class ReadingManifest {
  const ReadingManifest({
    required this.editionId,
    required this.sourceSha256,
    required this.textVersion,
    required this.blocks,
  });

  factory ReadingManifest.fromJson(Json json) => ReadingManifest(
    editionId: switch (json['editionId']) {
      final v? => v as String,
      _ => throw const FormatException('editionId'),
    },
    sourceSha256: switch (json['sourceSha256']) {
      final v? => v as String,
      _ => throw const FormatException('sourceSha256'),
    },
    textVersion: switch (json['textVersion']) {
      final v? => v as String,
      _ => throw const FormatException('textVersion'),
    },
    blocks: switch (json['blocks']) {
      final v? => [
        for (final e in v as List) BlockDescriptor.fromJson(e as Json),
      ],
      _ => throw const FormatException('blocks'),
    },
  );

  final String editionId;
  final String sourceSha256;
  final String textVersion;
  final List<BlockDescriptor> blocks;

  Json toJson() => {
    'editionId': editionId,
    'sourceSha256': sourceSha256,
    'textVersion': textVersion,
    'blocks': [for (final e in blocks) e.toJson()],
  };
}

enum ReadingMarkKind {
  heading('heading'),
  epigraph('epigraph'),
  em('em'),
  strong('strong'),
  note('note'),
  figure('figure');

  const ReadingMarkKind(this.wire);
  final String wire;

  static ReadingMarkKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ReadingMarkKind: $value'),
  );

  String toJson() => wire;
}

final class ReadingMark {
  const ReadingMark({
    required this.start,
    required this.end,
    required this.kind,
    this.level,
    this.note,
    this.image,
    this.alt,
  });

  factory ReadingMark.fromJson(Json json) => ReadingMark(
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    kind: switch (json['kind']) {
      final v? => ReadingMarkKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    level: switch (json['level']) {
      null => null,
      final v => (v as num).toInt(),
    },
    note: switch (json['note']) {
      null => null,
      final v => v as String,
    },
    image: switch (json['image']) {
      null => null,
      final v => v as String,
    },
    alt: switch (json['alt']) {
      null => null,
      final v => v as String,
    },
  );

  final int start;
  final int end;
  final ReadingMarkKind kind;
  final int? level;
  final String? note;
  final String? image;
  final String? alt;

  Json toJson() => {
    'start': start,
    'end': end,
    'kind': kind.toJson(),
    if (level != null) 'level': level!,
    if (note != null) 'note': note!,
    if (image != null) 'image': image!,
    if (alt != null) 'alt': alt!,
  };
}

final class ReadingReach {
  const ReadingReach({this.href, this.offset, this.done});

  factory ReadingReach.fromJson(Json json) => ReadingReach(
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    offset: switch (json['offset']) {
      null => null,
      final v => (v as num).toInt(),
    },
    done: switch (json['done']) {
      null => null,
      final v => v as bool,
    },
  );

  final String? href;
  final int? offset;
  final bool? done;

  Json toJson() => {
    if (href != null) 'href': href!,
    if (offset != null) 'offset': offset!,
    if (done != null) 'done': done!,
  };
}

final class ReadingStats {
  const ReadingStats({
    required this.zone,
    required this.today,
    this.countingSince,
    this.countingSinceDay,
    this.week,
    this.month,
    this.year,
    this.streak,
    this.wordsPerMinute,
    this.days,
    this.books,
    this.goals,
    this.minutesToday,
  });

  factory ReadingStats.fromJson(Json json) => ReadingStats(
    zone: switch (json['zone']) {
      final v? => v as String,
      _ => throw const FormatException('zone'),
    },
    today: switch (json['today']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('today'),
    },
    countingSince: switch (json['countingSince']) {
      null => null,
      final v => (v as num).toInt(),
    },
    countingSinceDay: switch (json['countingSinceDay']) {
      null => null,
      final v => (v as num).toInt(),
    },
    week: switch (json['week']) {
      null => null,
      final v => StatsPeriod.fromJson(v as Json),
    },
    month: switch (json['month']) {
      null => null,
      final v => StatsPeriod.fromJson(v as Json),
    },
    year: switch (json['year']) {
      null => null,
      final v => StatsPeriod.fromJson(v as Json),
    },
    streak: switch (json['streak']) {
      null => null,
      final v => ReadingStreak.fromJson(v as Json),
    },
    wordsPerMinute: switch (json['wordsPerMinute']) {
      null => null,
      final v => (v as num).toInt(),
    },
    days: switch (json['days']) {
      null => null,
      final v => [for (final e in v as List) ReadingDay.fromJson(e as Json)],
    },
    books: switch (json['books']) {
      null => null,
      final v => [for (final e in v as List) BookHistory.fromJson(e as Json)],
    },
    goals: switch (json['goals']) {
      null => null,
      final v => ReadingGoals.fromJson(v as Json),
    },
    minutesToday: switch (json['minutesToday']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String zone;
  final int today;
  final int? countingSince;
  final int? countingSinceDay;
  final StatsPeriod? week;
  final StatsPeriod? month;
  final StatsPeriod? year;
  final ReadingStreak? streak;
  final int? wordsPerMinute;
  final List<ReadingDay>? days;
  final List<BookHistory>? books;
  final ReadingGoals? goals;
  final int? minutesToday;

  Json toJson() => {
    'zone': zone,
    'today': today,
    if (countingSince != null) 'countingSince': countingSince!,
    if (countingSinceDay != null) 'countingSinceDay': countingSinceDay!,
    if (week != null) 'week': week!.toJson(),
    if (month != null) 'month': month!.toJson(),
    if (year != null) 'year': year!.toJson(),
    if (streak != null) 'streak': streak!.toJson(),
    if (wordsPerMinute != null) 'wordsPerMinute': wordsPerMinute!,
    if (days != null) 'days': [for (final e in days!) e.toJson()],
    if (books != null) 'books': [for (final e in books!) e.toJson()],
    if (goals != null) 'goals': goals!.toJson(),
    if (minutesToday != null) 'minutesToday': minutesToday!,
  };
}

final class ReadingStreak {
  const ReadingStreak({this.days, this.longest, this.readToday});

  factory ReadingStreak.fromJson(Json json) => ReadingStreak(
    days: switch (json['days']) {
      null => null,
      final v => (v as num).toInt(),
    },
    longest: switch (json['longest']) {
      null => null,
      final v => (v as num).toInt(),
    },
    readToday: switch (json['readToday']) {
      null => null,
      final v => v as bool,
    },
  );

  final int? days;
  final int? longest;
  final bool? readToday;

  Json toJson() => {
    if (days != null) 'days': days!,
    if (longest != null) 'longest': longest!,
    if (readToday != null) 'readToday': readToday!,
  };
}

final class ReadingWriter {
  const ReadingWriter({
    required this.epoch,
    required this.offset,
    required this.expiresAt,
  });

  factory ReadingWriter.fromJson(Json json) => ReadingWriter(
    epoch: switch (json['epoch']) {
      final v? => v as String,
      _ => throw const FormatException('epoch'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    expiresAt: switch (json['expiresAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('expiresAt'),
    },
  );

  final String epoch;
  final int offset;
  final int expiresAt;

  Json toJson() => {'epoch': epoch, 'offset': offset, 'expiresAt': expiresAt};
}

final class ReadingWriterInput {
  const ReadingWriterInput({
    required this.href,
    required this.offset,
    required this.baseRevision,
  });

  factory ReadingWriterInput.fromJson(Json json) => ReadingWriterInput(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    baseRevision: switch (json['baseRevision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('baseRevision'),
    },
  );

  final String href;
  final int offset;
  final int baseRevision;

  Json toJson() => {
    'href': href,
    'offset': offset,
    'baseRevision': baseRevision,
  };
}

final class RecapBoundary {
  const RecapBoundary({required this.from, required this.to, this.title});

  factory RecapBoundary.fromJson(Json json) => RecapBoundary(
    from: switch (json['from']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('from'),
    },
    to: switch (json['to']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('to'),
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
  );

  final int from;
  final int to;
  final String? title;

  Json toJson() => {'from': from, 'to': to, if (title != null) 'title': title!};
}

final class RecapScopes {
  const RecapScopes({this.upTo, this.current, this.since, this.people});

  factory RecapScopes.fromJson(Json json) => RecapScopes(
    upTo: switch (json['upTo']) {
      null => null,
      final v => (v as num).toInt(),
    },
    current: switch (json['current']) {
      null => null,
      final v => RecapBoundary.fromJson(v as Json),
    },
    since: switch (json['since']) {
      null => null,
      final v => RecapBoundary.fromJson(v as Json),
    },
    people: switch (json['people']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final int? upTo;
  final RecapBoundary? current;
  final RecapBoundary? since;
  final List<String>? people;

  Json toJson() => {
    if (upTo != null) 'upTo': upTo!,
    if (current != null) 'current': current!.toJson(),
    if (since != null) 'since': since!.toJson(),
    if (people != null) 'people': people!,
  };
}

final class ReceiptResolution {
  const ReceiptResolution({required this.notCharged});

  factory ReceiptResolution.fromJson(Json json) => ReceiptResolution(
    notCharged: switch (json['notCharged']) {
      final v? => v as bool,
      _ => throw const FormatException('notCharged'),
    },
  );

  final bool notCharged;

  Json toJson() => {'notCharged': notCharged};
}

final class RecoveryKeyConfirmation {
  const RecoveryKeyConfirmation({required this.end});

  factory RecoveryKeyConfirmation.fromJson(Json json) =>
      RecoveryKeyConfirmation(
        end: switch (json['end']) {
          final v? => v as String,
          _ => throw const FormatException('end'),
        },
      );

  final String end;

  Json toJson() => {'end': end};
}

final class RemoteCommand {
  const RemoteCommand({required this.id, required this.action});

  factory RemoteCommand.fromJson(Json json) => RemoteCommand(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    action: switch (json['action']) {
      final v? => v as String,
      _ => throw const FormatException('action'),
    },
  );

  final String id;
  final String action;

  Json toJson() => {'id': id, 'action': action};
}

final class RemoteCommandInput {
  const RemoteCommandInput({required this.action});

  factory RemoteCommandInput.fromJson(Json json) => RemoteCommandInput(
    action: switch (json['action']) {
      final v? => v as String,
      _ => throw const FormatException('action'),
    },
  );

  final String action;

  Json toJson() => {'action': action};
}

final class RemoteField {
  const RemoteField({
    required this.id,
    required this.label,
    required this.text,
  });

  factory RemoteField.fromJson(Json json) => RemoteField(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
  );

  final String id;
  final String label;
  final String text;

  Json toJson() => {'id': id, 'label': label, 'text': text};
}

final class RemoteFilm {
  const RemoteFilm({
    required this.work,
    required this.title,
    this.series,
    this.trailer,
    required this.positionMs,
    this.durationMs,
    this.sounds,
    this.subtitles,
    this.sound,
    this.subtitle,
  });

  factory RemoteFilm.fromJson(Json json) => RemoteFilm(
    work: switch (json['work']) {
      final v? => v as String,
      _ => throw const FormatException('work'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    series: switch (json['series']) {
      null => null,
      final v => v as String,
    },
    trailer: switch (json['trailer']) {
      null => null,
      final v => v as bool,
    },
    positionMs: switch (json['positionMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('positionMs'),
    },
    durationMs: switch (json['durationMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    sounds: switch (json['sounds']) {
      null => null,
      final v => [for (final e in v as List) RemoteTrack.fromJson(e as Json)],
    },
    subtitles: switch (json['subtitles']) {
      null => null,
      final v => [for (final e in v as List) RemoteTrack.fromJson(e as Json)],
    },
    sound: switch (json['sound']) {
      null => null,
      final v => v as String,
    },
    subtitle: switch (json['subtitle']) {
      null => null,
      final v => v as String,
    },
  );

  final String work;
  final String title;
  final String? series;
  final bool? trailer;
  final int positionMs;
  final int? durationMs;
  final List<RemoteTrack>? sounds;
  final List<RemoteTrack>? subtitles;
  final String? sound;
  final String? subtitle;

  Json toJson() => {
    'work': work,
    'title': title,
    if (series != null) 'series': series!,
    if (trailer != null) 'trailer': trailer!,
    'positionMs': positionMs,
    if (durationMs != null) 'durationMs': durationMs!,
    if (sounds != null) 'sounds': [for (final e in sounds!) e.toJson()],
    if (subtitles != null)
      'subtitles': [for (final e in subtitles!) e.toJson()],
    if (sound != null) 'sound': sound!,
    if (subtitle != null) 'subtitle': subtitle!,
  };
}

final class RemoteHandoff {
  const RemoteHandoff({
    required this.id,
    required this.kind,
    this.bookId,
    this.target,
    this.title,
    this.link,
  });

  factory RemoteHandoff.fromJson(Json json) => RemoteHandoff(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    target: switch (json['target']) {
      null => null,
      final v => v as String,
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    link: switch (json['link']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String kind;
  final String? bookId;
  final String? target;
  final String? title;
  final String? link;

  Json toJson() => {
    'id': id,
    'kind': kind,
    if (bookId != null) 'bookId': bookId!,
    if (target != null) 'target': target!,
    if (title != null) 'title': title!,
    if (link != null) 'link': link!,
  };
}

final class RemoteNow {
  const RemoteNow({
    required this.deviceId,
    required this.device,
    required this.live,
    this.mode,
    this.bookId,
    this.title,
    this.chapter,
    this.href,
    this.offset,
    this.playing,
    this.passage,
    this.passageStart,
    this.passageEnd,
    this.updatedAt,
  });

  factory RemoteNow.fromJson(Json json) => RemoteNow(
    deviceId: switch (json['deviceId']) {
      final v? => v as String,
      _ => throw const FormatException('deviceId'),
    },
    device: switch (json['device']) {
      final v? => v as String,
      _ => throw const FormatException('device'),
    },
    live: switch (json['live']) {
      final v? => v as bool,
      _ => throw const FormatException('live'),
    },
    mode: switch (json['mode']) {
      null => null,
      final v => v as String,
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    offset: switch (json['offset']) {
      null => null,
      final v => (v as num).toInt(),
    },
    playing: switch (json['playing']) {
      null => null,
      final v => v as bool,
    },
    passage: switch (json['passage']) {
      null => null,
      final v => v as String,
    },
    passageStart: switch (json['passageStart']) {
      null => null,
      final v => (v as num).toInt(),
    },
    passageEnd: switch (json['passageEnd']) {
      null => null,
      final v => (v as num).toInt(),
    },
    updatedAt: switch (json['updatedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String deviceId;
  final String device;
  final bool live;
  final String? mode;
  final String? bookId;
  final String? title;
  final String? chapter;
  final String? href;
  final int? offset;
  final bool? playing;
  final String? passage;
  final int? passageStart;
  final int? passageEnd;
  final int? updatedAt;

  Json toJson() => {
    'deviceId': deviceId,
    'device': device,
    'live': live,
    if (mode != null) 'mode': mode!,
    if (bookId != null) 'bookId': bookId!,
    if (title != null) 'title': title!,
    if (chapter != null) 'chapter': chapter!,
    if (href != null) 'href': href!,
    if (offset != null) 'offset': offset!,
    if (playing != null) 'playing': playing!,
    if (passage != null) 'passage': passage!,
    if (passageStart != null) 'passageStart': passageStart!,
    if (passageEnd != null) 'passageEnd': passageEnd!,
    if (updatedAt != null) 'updatedAt': updatedAt!,
  };
}

final class RemoteScreen {
  const RemoteScreen({
    required this.deviceId,
    required this.device,
    required this.live,
    this.mode,
    this.bookId,
    this.editionId,
    this.title,
    this.chapter,
    this.section,
    this.href,
    this.offset,
    this.percent,
    this.playing,
    this.speed,
    this.slowest,
    this.fastest,
    this.saved,
    this.bookmarked,
    required this.can,
    this.field,
    this.showing,
    this.handoff,
    this.film,
    this.passage,
    this.passageStart,
    this.passageEnd,
    this.updatedAt,
    required this.asks,
    required this.askFirst,
    this.ai,
    this.aiByUse,
  });

  factory RemoteScreen.fromJson(Json json) => RemoteScreen(
    deviceId: switch (json['deviceId']) {
      final v? => v as String,
      _ => throw const FormatException('deviceId'),
    },
    device: switch (json['device']) {
      final v? => v as String,
      _ => throw const FormatException('device'),
    },
    live: switch (json['live']) {
      final v? => v as bool,
      _ => throw const FormatException('live'),
    },
    mode: switch (json['mode']) {
      null => null,
      final v => v as String,
    },
    bookId: switch (json['bookId']) {
      null => null,
      final v => v as String,
    },
    editionId: switch (json['editionId']) {
      null => null,
      final v => v as String,
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => v as String,
    },
    section: switch (json['section']) {
      null => null,
      final v => (v as num).toInt(),
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
    offset: switch (json['offset']) {
      null => null,
      final v => (v as num).toInt(),
    },
    percent: switch (json['percent']) {
      null => null,
      final v => (v as num).toInt(),
    },
    playing: switch (json['playing']) {
      null => null,
      final v => v as bool,
    },
    speed: switch (json['speed']) {
      null => null,
      final v => (v as num).toInt(),
    },
    slowest: switch (json['slowest']) {
      null => null,
      final v => (v as num).toInt(),
    },
    fastest: switch (json['fastest']) {
      null => null,
      final v => (v as num).toInt(),
    },
    saved: switch (json['saved']) {
      null => null,
      final v => v as bool,
    },
    bookmarked: switch (json['bookmarked']) {
      null => null,
      final v => v as bool,
    },
    can: switch (json['can']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('can'),
    },
    field: switch (json['field']) {
      null => null,
      final v => RemoteField.fromJson(v as Json),
    },
    showing: switch (json['showing']) {
      null => null,
      final v => v as String,
    },
    handoff: switch (json['handoff']) {
      null => null,
      final v => RemoteHandoff.fromJson(v as Json),
    },
    film: switch (json['film']) {
      null => null,
      final v => RemoteFilm.fromJson(v as Json),
    },
    passage: switch (json['passage']) {
      null => null,
      final v => v as String,
    },
    passageStart: switch (json['passageStart']) {
      null => null,
      final v => (v as num).toInt(),
    },
    passageEnd: switch (json['passageEnd']) {
      null => null,
      final v => (v as num).toInt(),
    },
    updatedAt: switch (json['updatedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    asks: switch (json['asks']) {
      final v? => v as bool,
      _ => throw const FormatException('asks'),
    },
    askFirst: switch (json['askFirst']) {
      final v? => v as bool,
      _ => throw const FormatException('askFirst'),
    },
    ai: switch (json['ai']) {
      null => null,
      final v => v as bool,
    },
    aiByUse: switch (json['aiByUse']) {
      null => null,
      final v => v as bool,
    },
  );

  final String deviceId;
  final String device;
  final bool live;
  final String? mode;
  final String? bookId;
  final String? editionId;
  final String? title;
  final String? chapter;
  final int? section;
  final String? href;
  final int? offset;
  final int? percent;
  final bool? playing;
  final int? speed;
  final int? slowest;
  final int? fastest;
  final bool? saved;
  final bool? bookmarked;
  final List<String> can;
  final RemoteField? field;
  final String? showing;
  final RemoteHandoff? handoff;
  final RemoteFilm? film;
  final String? passage;
  final int? passageStart;
  final int? passageEnd;
  final int? updatedAt;
  final bool asks;
  final bool askFirst;
  final bool? ai;
  final bool? aiByUse;

  Json toJson() => {
    'deviceId': deviceId,
    'device': device,
    'live': live,
    if (mode != null) 'mode': mode!,
    if (bookId != null) 'bookId': bookId!,
    if (editionId != null) 'editionId': editionId!,
    if (title != null) 'title': title!,
    if (chapter != null) 'chapter': chapter!,
    if (section != null) 'section': section!,
    if (href != null) 'href': href!,
    if (offset != null) 'offset': offset!,
    if (percent != null) 'percent': percent!,
    if (playing != null) 'playing': playing!,
    if (speed != null) 'speed': speed!,
    if (slowest != null) 'slowest': slowest!,
    if (fastest != null) 'fastest': fastest!,
    if (saved != null) 'saved': saved!,
    if (bookmarked != null) 'bookmarked': bookmarked!,
    'can': can,
    if (field != null) 'field': field!.toJson(),
    if (showing != null) 'showing': showing!,
    if (handoff != null) 'handoff': handoff!.toJson(),
    if (film != null) 'film': film!.toJson(),
    if (passage != null) 'passage': passage!,
    if (passageStart != null) 'passageStart': passageStart!,
    if (passageEnd != null) 'passageEnd': passageEnd!,
    if (updatedAt != null) 'updatedAt': updatedAt!,
    'asks': asks,
    'askFirst': askFirst,
    if (ai != null) 'ai': ai!,
    if (aiByUse != null) 'aiByUse': aiByUse!,
  };
}

final class RemoteScreens {
  const RemoteScreens({
    required this.version,
    required this.devices,
    this.changed,
  });

  factory RemoteScreens.fromJson(Json json) => RemoteScreens(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    devices: switch (json['devices']) {
      final v? => [for (final e in v as List) RemoteScreen.fromJson(e as Json)],
      _ => throw const FormatException('devices'),
    },
    changed: switch (json['changed']) {
      null => null,
      final v => v as String,
    },
  );

  final String version;
  final List<RemoteScreen> devices;
  final String? changed;

  Json toJson() => {
    'version': version,
    'devices': [for (final e in devices) e.toJson()],
    if (changed != null) 'changed': changed!,
  };
}

final class RemoteTrack {
  const RemoteTrack({
    required this.id,
    this.name_,
    this.language,
    this.forced,
    this.sounds,
  });

  factory RemoteTrack.fromJson(Json json) => RemoteTrack(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      null => null,
      final v => v as String,
    },
    language: switch (json['language']) {
      null => null,
      final v => v as String,
    },
    forced: switch (json['forced']) {
      null => null,
      final v => v as bool,
    },
    sounds: switch (json['sounds']) {
      null => null,
      final v => v as bool,
    },
  );

  final String id;
  final String? name_;
  final String? language;
  final bool? forced;
  final bool? sounds;

  Json toJson() => {
    'id': id,
    if (name_ != null) 'name': name_!,
    if (language != null) 'language': language!,
    if (forced != null) 'forced': forced!,
    if (sounds != null) 'sounds': sounds!,
  };
}

enum RestoreStatusState {
  preparing('preparing'),
  restarting('restarting'),
  done('done'),
  failed('failed');

  const RestoreStatusState(this.wire);
  final String wire;

  static RestoreStatusState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown RestoreStatusState: $value'),
  );

  String toJson() => wire;
}

final class RestoreStatus {
  const RestoreStatus({
    required this.backup,
    required this.state,
    required this.at,
    this.reason,
    this.advice,
    this.accessKept,
    this.passwords,
    this.passkeys,
  });

  factory RestoreStatus.fromJson(Json json) => RestoreStatus(
    backup: switch (json['backup']) {
      final v? => v as String,
      _ => throw const FormatException('backup'),
    },
    state: switch (json['state']) {
      final v? => RestoreStatusState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    reason: switch (json['reason']) {
      null => null,
      final v => v as String,
    },
    advice: switch (json['advice']) {
      null => null,
      final v => v as String,
    },
    accessKept: switch (json['accessKept']) {
      null => null,
      final v => v as bool,
    },
    passwords: switch (json['passwords']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    passkeys: switch (json['passkeys']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final String backup;
  final RestoreStatusState state;
  final int at;
  final String? reason;
  final String? advice;
  final bool? accessKept;
  final List<String>? passwords;
  final List<String>? passkeys;

  Json toJson() => {
    'backup': backup,
    'state': state.toJson(),
    'at': at,
    if (reason != null) 'reason': reason!,
    if (advice != null) 'advice': advice!,
    if (accessKept != null) 'accessKept': accessKept!,
    if (passwords != null) 'passwords': passwords!,
    if (passkeys != null) 'passkeys': passkeys!,
  };
}

enum SavedBackupOrigin {
  manual('manual'),
  nightly('nightly'),
  beforeRestore('before-restore');

  const SavedBackupOrigin(this.wire);
  final String wire;

  static SavedBackupOrigin fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown SavedBackupOrigin: $value'),
  );

  String toJson() => wire;
}

final class SavedBackup {
  const SavedBackup({
    required this.name_,
    required this.origin,
    required this.at,
    required this.bytes,
  });

  factory SavedBackup.fromJson(Json json) => SavedBackup(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    origin: switch (json['origin']) {
      final v? => SavedBackupOrigin.fromJson(v),
      _ => throw const FormatException('origin'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    bytes: switch (json['bytes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('bytes'),
    },
  );

  final String name_;
  final SavedBackupOrigin origin;
  final int at;
  final int bytes;

  Json toJson() => {
    'name': name_,
    'origin': origin.toJson(),
    'at': at,
    'bytes': bytes,
  };
}

final class SavedParagraph {
  const SavedParagraph({required this.noteId});

  factory SavedParagraph.fromJson(Json json) => SavedParagraph(
    noteId: switch (json['noteId']) {
      final v? => v as String,
      _ => throw const FormatException('noteId'),
    },
  );

  final String noteId;

  Json toJson() => {'noteId': noteId};
}

final class ScreenFilm {
  const ScreenFilm({
    required this.id,
    required this.kind,
    required this.title,
    this.year,
    required this.identifiers,
    required this.copies,
    required this.trailers,
  });

  factory ScreenFilm.fromJson(Json json) => ScreenFilm(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => ScreenKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    year: switch (json['year']) {
      null => null,
      final v => (v as num).toInt(),
    },
    identifiers: switch (json['identifiers']) {
      final v? => [
        for (final e in v as List) ScreenIdentifier.fromJson(e as Json),
      ],
      _ => throw const FormatException('identifiers'),
    },
    copies: switch (json['copies']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('copies'),
    },
    trailers: switch (json['trailers']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('trailers'),
    },
  );

  final String id;
  final ScreenKind kind;
  final String title;
  final int? year;
  final List<ScreenIdentifier> identifiers;
  final int copies;
  final int trailers;

  Json toJson() => {
    'id': id,
    'kind': kind.toJson(),
    'title': title,
    if (year != null) 'year': year!,
    'identifiers': [for (final e in identifiers) e.toJson()],
    'copies': copies,
    'trailers': trailers,
  };
}

final class ScreenFilmNamed {
  const ScreenFilmNamed({
    required this.kind,
    required this.title,
    this.year,
    required this.identifiers,
  });

  factory ScreenFilmNamed.fromJson(Json json) => ScreenFilmNamed(
    kind: switch (json['kind']) {
      final v? => ScreenKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    year: switch (json['year']) {
      null => null,
      final v => (v as num).toInt(),
    },
    identifiers: switch (json['identifiers']) {
      final v? => [
        for (final e in v as List) ScreenIdentifier.fromJson(e as Json),
      ],
      _ => throw const FormatException('identifiers'),
    },
  );

  final ScreenKind kind;
  final String title;
  final int? year;
  final List<ScreenIdentifier> identifiers;

  Json toJson() => {
    'kind': kind.toJson(),
    'title': title,
    if (year != null) 'year': year!,
    'identifiers': [for (final e in identifiers) e.toJson()],
  };
}

final class ScreenFilms {
  const ScreenFilms({required this.films, required this.more});

  factory ScreenFilms.fromJson(Json json) => ScreenFilms(
    films: switch (json['films']) {
      final v? => [for (final e in v as List) ScreenFilm.fromJson(e as Json)],
      _ => throw const FormatException('films'),
    },
    more: switch (json['more']) {
      final v? => v as bool,
      _ => throw const FormatException('more'),
    },
  );

  final List<ScreenFilm> films;
  final bool more;

  Json toJson() => {
    'films': [for (final e in films) e.toJson()],
    'more': more,
  };
}

final class ScreenIdentifier {
  const ScreenIdentifier({required this.kind, required this.value});

  factory ScreenIdentifier.fromJson(Json json) => ScreenIdentifier(
    kind: switch (json['kind']) {
      final v? => ScreenIdentifierKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    value: switch (json['value']) {
      final v? => v as String,
      _ => throw const FormatException('value'),
    },
  );

  final ScreenIdentifierKind kind;
  final String value;

  Json toJson() => {'kind': kind.toJson(), 'value': value};
}

enum ScreenIdentifierKind {
  imdb('imdb'),
  tmdb('tmdb'),
  tvdb('tvdb'),
  wikidata('wikidata');

  const ScreenIdentifierKind(this.wire);
  final String wire;

  static ScreenIdentifierKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ScreenIdentifierKind: $value'),
  );

  String toJson() => wire;
}

enum ScreenKind {
  film('film'),
  series('series');

  const ScreenKind(this.wire);
  final String wire;

  static ScreenKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ScreenKind: $value'),
  );

  String toJson() => wire;
}

final class ScreenLink {
  const ScreenLink({
    required this.id,
    required this.about,
    required this.relation,
    required this.film,
    required this.suggestions,
  });

  factory ScreenLink.fromJson(Json json) => ScreenLink(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    about: switch (json['about']) {
      final v? => ScreenLinkAbout.fromJson(v),
      _ => throw const FormatException('about'),
    },
    relation: switch (json['relation']) {
      final v? => ScreenRelation.fromJson(v),
      _ => throw const FormatException('relation'),
    },
    film: switch (json['film']) {
      final v? => ScreenFilm.fromJson(v as Json),
      _ => throw const FormatException('film'),
    },
    suggestions: switch (json['suggestions']) {
      final v? => [for (final e in v as List) ScreenFilm.fromJson(e as Json)],
      _ => throw const FormatException('suggestions'),
    },
  );

  final String id;
  final ScreenLinkAbout about;
  final ScreenRelation relation;
  final ScreenFilm film;
  final List<ScreenFilm> suggestions;

  Json toJson() => {
    'id': id,
    'about': about.toJson(),
    'relation': relation.toJson(),
    'film': film.toJson(),
    'suggestions': [for (final e in suggestions) e.toJson()],
  };
}

enum ScreenLinkAbout {
  book('book'),
  series('series');

  const ScreenLinkAbout(this.wire);
  final String wire;

  static ScreenLinkAbout fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ScreenLinkAbout: $value'),
  );

  String toJson() => wire;
}

final class ScreenLinkChange {
  const ScreenLinkChange({required this.relation, this.film, this.named});

  factory ScreenLinkChange.fromJson(Json json) => ScreenLinkChange(
    relation: switch (json['relation']) {
      final v? => ScreenRelation.fromJson(v),
      _ => throw const FormatException('relation'),
    },
    film: switch (json['film']) {
      null => null,
      final v => v as String,
    },
    named: switch (json['named']) {
      null => null,
      final v => ScreenFilmNamed.fromJson(v as Json),
    },
  );

  final ScreenRelation relation;
  final String? film;
  final ScreenFilmNamed? named;

  Json toJson() => {
    'relation': relation.toJson(),
    if (film != null) 'film': film!,
    if (named != null) 'named': named!.toJson(),
  };
}

final class ScreenLinkNew {
  const ScreenLinkNew({
    required this.book,
    required this.about,
    required this.film,
  });

  factory ScreenLinkNew.fromJson(Json json) => ScreenLinkNew(
    book: switch (json['book']) {
      final v? => v as String,
      _ => throw const FormatException('book'),
    },
    about: switch (json['about']) {
      final v? => ScreenLinkAbout.fromJson(v),
      _ => throw const FormatException('about'),
    },
    film: switch (json['film']) {
      final v? => ScreenLinkChange.fromJson(v as Json),
      _ => throw const FormatException('film'),
    },
  );

  final String book;
  final ScreenLinkAbout about;
  final ScreenLinkChange film;

  Json toJson() => {
    'book': book,
    'about': about.toJson(),
    'film': film.toJson(),
  };
}

final class ScreenLinks {
  const ScreenLinks({required this.links, this.series});

  factory ScreenLinks.fromJson(Json json) => ScreenLinks(
    links: switch (json['links']) {
      final v? => [for (final e in v as List) ScreenLink.fromJson(e as Json)],
      _ => throw const FormatException('links'),
    },
    series: switch (json['series']) {
      null => null,
      final v => v as String,
    },
  );

  final List<ScreenLink> links;
  final String? series;

  Json toJson() => {
    'links': [for (final e in links) e.toJson()],
    if (series != null) 'series': series!,
  };
}

enum ScreenRelation {
  adaptation('adaptation'),
  looselyBased('loosely_based'),
  novelisation('novelisation'),
  about('about');

  const ScreenRelation(this.wire);
  final String wire;

  static ScreenRelation fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ScreenRelation: $value'),
  );

  String toJson() => wire;
}

final class SearchResults {
  const SearchResults({
    required this.query,
    this.top,
    this.books,
    this.series,
    this.authors,
    this.suggestion,
    this.people,
  });

  factory SearchResults.fromJson(Json json) => SearchResults(
    query: switch (json['query']) {
      final v? => v as String,
      _ => throw const FormatException('query'),
    },
    top: switch (json['top']) {
      null => null,
      final v => ShelfBook.fromJson(v as Json),
    },
    books: switch (json['books']) {
      null => null,
      final v => [for (final e in v as List) ShelfBook.fromJson(e as Json)],
    },
    series: switch (json['series']) {
      null => null,
      final v => [for (final e in v as List) SeriesGroup.fromJson(e as Json)],
    },
    authors: switch (json['authors']) {
      null => null,
      final v => [for (final e in v as List) Author.fromJson(e as Json)],
    },
    suggestion: switch (json['suggestion']) {
      null => null,
      final v => v as String,
    },
    people: switch (json['people']) {
      null => null,
      final v => [for (final e in v as List) PersonResult.fromJson(e as Json)],
    },
  );

  final String query;
  final ShelfBook? top;
  final List<ShelfBook>? books;
  final List<SeriesGroup>? series;
  final List<Author>? authors;
  final String? suggestion;
  final List<PersonResult>? people;

  Json toJson() => {
    'query': query,
    if (top != null) 'top': top!.toJson(),
    if (books != null) 'books': [for (final e in books!) e.toJson()],
    if (series != null) 'series': [for (final e in series!) e.toJson()],
    if (authors != null) 'authors': [for (final e in authors!) e.toJson()],
    if (suggestion != null) 'suggestion': suggestion!,
    if (people != null) 'people': [for (final e in people!) e.toJson()],
  };
}

final class SectionInfo {
  const SectionInfo({
    required this.href,
    required this.index_,
    required this.length,
    this.chapter,
    this.minutes,
    this.notes,
    this.words,
    this.completed,
    this.title,
    this.depth,
  });

  factory SectionInfo.fromJson(Json json) => SectionInfo(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    index_: switch (json['index']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('index'),
    },
    length: switch (json['length']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('length'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    minutes: switch (json['minutes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    notes: switch (json['notes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    words: switch (json['words']) {
      null => null,
      final v => (v as num).toInt(),
    },
    completed: switch (json['completed']) {
      null => null,
      final v => v as bool,
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    depth: switch (json['depth']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String href;
  final int index_;
  final int length;
  final int? chapter;
  final int? minutes;
  final int? notes;
  final int? words;
  final bool? completed;
  final String? title;
  final int? depth;

  Json toJson() => {
    'href': href,
    'index': index_,
    'length': length,
    if (chapter != null) 'chapter': chapter!,
    if (minutes != null) 'minutes': minutes!,
    if (notes != null) 'notes': notes!,
    if (words != null) 'words': words!,
    if (completed != null) 'completed': completed!,
    if (title != null) 'title': title!,
    if (depth != null) 'depth': depth!,
  };
}

final class SentCopy {
  const SentCopy({
    required this.number,
    required this.madeAt,
    required this.sentAt,
    required this.bytes,
  });

  factory SentCopy.fromJson(Json json) => SentCopy(
    number: switch (json['number']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('number'),
    },
    madeAt: switch (json['madeAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('madeAt'),
    },
    sentAt: switch (json['sentAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('sentAt'),
    },
    bytes: switch (json['bytes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('bytes'),
    },
  );

  final int number;
  final int madeAt;
  final int sentAt;
  final int bytes;

  Json toJson() => {
    'number': number,
    'madeAt': madeAt,
    'sentAt': sentAt,
    'bytes': bytes,
  };
}

enum SeriesDetailSummaryOf {
  series('series'),
  book('book');

  const SeriesDetailSummaryOf(this.wire);
  final String wire;

  static SeriesDetailSummaryOf fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown SeriesDetailSummaryOf: $value'),
  );

  String toJson() => wire;
}

final class SeriesDetail {
  const SeriesDetail({
    required this.id,
    required this.name_,
    this.author,
    this.authorId,
    required this.books,
    this.summary,
    this.summaryOf,
    this.summaryBook,
    this.genres,
    this.firstYear,
    this.lastYear,
    this.next,
    this.nextSummary,
    this.read,
    this.missing,
    this.publishedFrom,
    this.publishedTo,
  });

  factory SeriesDetail.fromJson(Json json) => SeriesDetail(
    id: switch (json['id']) {
      final v? => ProviderId.fromJson(v),
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    author: switch (json['author']) {
      null => null,
      final v => v as String,
    },
    authorId: switch (json['authorId']) {
      null => null,
      final v => ProviderId.fromJson(v),
    },
    books: switch (json['books']) {
      final v? => [for (final e in v as List) ShelfBook.fromJson(e as Json)],
      _ => throw const FormatException('books'),
    },
    summary: switch (json['summary']) {
      null => null,
      final v => v as String,
    },
    summaryOf: switch (json['summaryOf']) {
      null => null,
      final v => SeriesDetailSummaryOf.fromJson(v),
    },
    summaryBook: switch (json['summaryBook']) {
      null => null,
      final v => v as String,
    },
    genres: switch (json['genres']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    firstYear: switch (json['firstYear']) {
      null => null,
      final v => (v as num).toInt(),
    },
    lastYear: switch (json['lastYear']) {
      null => null,
      final v => (v as num).toInt(),
    },
    next: switch (json['next']) {
      null => null,
      final v => v as String,
    },
    nextSummary: switch (json['nextSummary']) {
      null => null,
      final v => v as String,
    },
    read: switch (json['read']) {
      null => null,
      final v => (v as num).toInt(),
    },
    missing: switch (json['missing']) {
      null => null,
      final v => [for (final e in v as List) (e as num).toInt()],
    },
    publishedFrom: switch (json['publishedFrom']) {
      null => null,
      final v => (v as num).toInt(),
    },
    publishedTo: switch (json['publishedTo']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final ProviderId id;
  final String name_;
  final String? author;
  final ProviderId? authorId;
  final List<ShelfBook> books;
  final String? summary;
  final SeriesDetailSummaryOf? summaryOf;
  final String? summaryBook;
  final List<String>? genres;
  final int? firstYear;
  final int? lastYear;
  final String? next;
  final String? nextSummary;
  final int? read;
  final List<int>? missing;
  final int? publishedFrom;
  final int? publishedTo;

  Json toJson() => {
    'id': id.toJson(),
    'name': name_,
    if (author != null) 'author': author!,
    if (authorId != null) 'authorId': authorId!.toJson(),
    'books': [for (final e in books) e.toJson()],
    if (summary != null) 'summary': summary!,
    if (summaryOf != null) 'summaryOf': summaryOf!.toJson(),
    if (summaryBook != null) 'summaryBook': summaryBook!,
    if (genres != null) 'genres': genres!,
    if (firstYear != null) 'firstYear': firstYear!,
    if (lastYear != null) 'lastYear': lastYear!,
    if (next != null) 'next': next!,
    if (nextSummary != null) 'nextSummary': nextSummary!,
    if (read != null) 'read': read!,
    if (missing != null) 'missing': missing!,
    if (publishedFrom != null) 'publishedFrom': publishedFrom!,
    if (publishedTo != null) 'publishedTo': publishedTo!,
  };
}

enum SeriesGroupStatus {
  unread('unread'),
  reading('reading'),
  finished('finished');

  const SeriesGroupStatus(this.wire);
  final String wire;

  static SeriesGroupStatus fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown SeriesGroupStatus: $value'),
  );

  String toJson() => wire;
}

final class SeriesGroup {
  const SeriesGroup({
    required this.id,
    required this.name_,
    this.books,
    this.author,
    this.cover,
    this.firstYear,
    this.lastYear,
    this.read,
    this.status,
    this.letter,
    this.publishedFrom,
    this.publishedTo,
    this.covers,
    this.missing,
  });

  factory SeriesGroup.fromJson(Json json) => SeriesGroup(
    id: switch (json['id']) {
      final v? => ProviderId.fromJson(v),
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    books: switch (json['books']) {
      null => null,
      final v => (v as num).toInt(),
    },
    author: switch (json['author']) {
      null => null,
      final v => v as String,
    },
    cover: switch (json['cover']) {
      null => null,
      final v => v as String,
    },
    firstYear: switch (json['firstYear']) {
      null => null,
      final v => (v as num).toInt(),
    },
    lastYear: switch (json['lastYear']) {
      null => null,
      final v => (v as num).toInt(),
    },
    read: switch (json['read']) {
      null => null,
      final v => (v as num).toInt(),
    },
    status: switch (json['status']) {
      null => null,
      final v => SeriesGroupStatus.fromJson(v),
    },
    letter: switch (json['letter']) {
      null => null,
      final v => v as String,
    },
    publishedFrom: switch (json['publishedFrom']) {
      null => null,
      final v => (v as num).toInt(),
    },
    publishedTo: switch (json['publishedTo']) {
      null => null,
      final v => (v as num).toInt(),
    },
    covers: switch (json['covers']) {
      null => null,
      final v => [for (final e in v as List) CoverBook.fromJson(e as Json)],
    },
    missing: switch (json['missing']) {
      null => null,
      final v => [for (final e in v as List) (e as num).toInt()],
    },
  );

  final ProviderId id;
  final String name_;
  final int? books;
  final String? author;
  final String? cover;
  final int? firstYear;
  final int? lastYear;
  final int? read;
  final SeriesGroupStatus? status;
  final String? letter;
  final int? publishedFrom;
  final int? publishedTo;
  final List<CoverBook>? covers;
  final List<int>? missing;

  Json toJson() => {
    'id': id.toJson(),
    'name': name_,
    if (books != null) 'books': books!,
    if (author != null) 'author': author!,
    if (cover != null) 'cover': cover!,
    if (firstYear != null) 'firstYear': firstYear!,
    if (lastYear != null) 'lastYear': lastYear!,
    if (read != null) 'read': read!,
    if (status != null) 'status': status!.toJson(),
    if (letter != null) 'letter': letter!,
    if (publishedFrom != null) 'publishedFrom': publishedFrom!,
    if (publishedTo != null) 'publishedTo': publishedTo!,
    if (covers != null) 'covers': [for (final e in covers!) e.toJson()],
    if (missing != null) 'missing': missing!,
  };
}

final class SeriesGroups {
  const SeriesGroups({required this.series});

  factory SeriesGroups.fromJson(Json json) => SeriesGroups(
    series: switch (json['series']) {
      final v? => [for (final e in v as List) SeriesGroup.fromJson(e as Json)],
      _ => throw const FormatException('series'),
    },
  );

  final List<SeriesGroup> series;

  Json toJson() => {
    'series': [for (final e in series) e.toJson()],
  };
}

enum ServerAddressReach {
  private('private'),
  public('public');

  const ServerAddressReach(this.wire);
  final String wire;

  static ServerAddressReach fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ServerAddressReach: $value'),
  );

  String toJson() => wire;
}

enum ServerAddressPhase {
  off('off'),
  starting('starting'),
  signIn('signIn'),
  approve('approve'),
  approvePublic('approvePublic'),
  certificate('certificate'),
  checking('checking'),
  ready('ready'),
  trouble('trouble');

  const ServerAddressPhase(this.wire);
  final String wire;

  static ServerAddressPhase fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ServerAddressPhase: $value'),
  );

  String toJson() => wire;
}

final class ServerAddress {
  const ServerAddress({
    required this.available,
    this.ownAddress,
    this.reach,
    required this.phase,
    required this.percent,
    this.link,
    this.origin,
    this.problem,
    this.signedInUntil,
    required this.endsSoon,
  });

  factory ServerAddress.fromJson(Json json) => ServerAddress(
    available: switch (json['available']) {
      final v? => v as bool,
      _ => throw const FormatException('available'),
    },
    ownAddress: switch (json['ownAddress']) {
      null => null,
      final v => v as String,
    },
    reach: switch (json['reach']) {
      null => null,
      final v => ServerAddressReach.fromJson(v),
    },
    phase: switch (json['phase']) {
      final v? => ServerAddressPhase.fromJson(v),
      _ => throw const FormatException('phase'),
    },
    percent: switch (json['percent']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('percent'),
    },
    link: switch (json['link']) {
      null => null,
      final v => v as String,
    },
    origin: switch (json['origin']) {
      null => null,
      final v => v as String,
    },
    problem: switch (json['problem']) {
      null => null,
      final v => ServerFault.fromJson(v as Json),
    },
    signedInUntil: switch (json['signedInUntil']) {
      null => null,
      final v => (v as num).toInt(),
    },
    endsSoon: switch (json['endsSoon']) {
      final v? => v as bool,
      _ => throw const FormatException('endsSoon'),
    },
  );

  final bool available;
  final String? ownAddress;
  final ServerAddressReach? reach;
  final ServerAddressPhase phase;
  final int percent;
  final String? link;
  final String? origin;
  final ServerFault? problem;
  final int? signedInUntil;
  final bool endsSoon;

  Json toJson() => {
    'available': available,
    if (ownAddress != null) 'ownAddress': ownAddress!,
    if (reach != null) 'reach': reach!.toJson(),
    'phase': phase.toJson(),
    'percent': percent,
    if (link != null) 'link': link!,
    if (origin != null) 'origin': origin!,
    if (problem != null) 'problem': problem!.toJson(),
    if (signedInUntil != null) 'signedInUntil': signedInUntil!,
    'endsSoon': endsSoon,
  };
}

final class ServerAlert {
  const ServerAlert({
    required this.id,
    required this.kind,
    required this.since,
    this.name_,
    this.action,
  });

  factory ServerAlert.fromJson(Json json) => ServerAlert(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    since: switch (json['since']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('since'),
    },
    name_: switch (json['name']) {
      null => null,
      final v => v as String,
    },
    action: switch (json['action']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String kind;
  final int since;
  final String? name_;
  final String? action;

  Json toJson() => {
    'id': id,
    'kind': kind,
    'since': since,
    if (name_ != null) 'name': name_!,
    if (action != null) 'action': action!,
  };
}

final class ServerAlerts {
  const ServerAlerts({required this.alerts, required this.setAside});

  factory ServerAlerts.fromJson(Json json) => ServerAlerts(
    alerts: switch (json['alerts']) {
      final v? => [for (final e in v as List) ServerAlert.fromJson(e as Json)],
      _ => throw const FormatException('alerts'),
    },
    setAside: switch (json['setAside']) {
      final v? => [for (final e in v as List) ServerAlert.fromJson(e as Json)],
      _ => throw const FormatException('setAside'),
    },
  );

  final List<ServerAlert> alerts;
  final List<ServerAlert> setAside;

  Json toJson() => {
    'alerts': [for (final e in alerts) e.toJson()],
    'setAside': [for (final e in setAside) e.toJson()],
  };
}

final class ServerBack {
  const ServerBack({
    required this.version,
    required this.since,
    required this.keepsWriting,
  });

  factory ServerBack.fromJson(Json json) => ServerBack(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    since: switch (json['since']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('since'),
    },
    keepsWriting: switch (json['keepsWriting']) {
      final v? => v as bool,
      _ => throw const FormatException('keepsWriting'),
    },
  );

  final String version;
  final int since;
  final bool keepsWriting;

  Json toJson() => {
    'version': version,
    'since': since,
    'keepsWriting': keepsWriting,
  };
}

final class ServerBackups {
  const ServerBackups({
    required this.backups,
    this.running,
    this.failed,
    required this.nightly,
    this.restore,
    this.storage,
    this.fetching,
    this.storagePlugin,
    this.storageLost,
  });

  factory ServerBackups.fromJson(Json json) => ServerBackups(
    backups: switch (json['backups']) {
      final v? => [for (final e in v as List) SavedBackup.fromJson(e as Json)],
      _ => throw const FormatException('backups'),
    },
    running: switch (json['running']) {
      null => null,
      final v => ServerJob.fromJson(v as Json),
    },
    failed: switch (json['failed']) {
      null => null,
      final v => ServerJob.fromJson(v as Json),
    },
    nightly: switch (json['nightly']) {
      final v? => v as bool,
      _ => throw const FormatException('nightly'),
    },
    restore: switch (json['restore']) {
      null => null,
      final v => RestoreStatus.fromJson(v as Json),
    },
    storage: switch (json['storage']) {
      null => null,
      final v => BackupStorage.fromJson(v as Json),
    },
    fetching: switch (json['fetching']) {
      null => null,
      final v => CopyFetch.fromJson(v as Json),
    },
    storagePlugin: switch (json['storagePlugin']) {
      null => null,
      final v => PluginNeed.fromJson(v as Json),
    },
    storageLost: switch (json['storageLost']) {
      null => null,
      final v => v as bool,
    },
  );

  final List<SavedBackup> backups;
  final ServerJob? running;
  final ServerJob? failed;
  final bool nightly;
  final RestoreStatus? restore;
  final BackupStorage? storage;
  final CopyFetch? fetching;
  final PluginNeed? storagePlugin;
  final bool? storageLost;

  Json toJson() => {
    'backups': [for (final e in backups) e.toJson()],
    if (running != null) 'running': running!.toJson(),
    if (failed != null) 'failed': failed!.toJson(),
    'nightly': nightly,
    if (restore != null) 'restore': restore!.toJson(),
    if (storage != null) 'storage': storage!.toJson(),
    if (fetching != null) 'fetching': fetching!.toJson(),
    if (storagePlugin != null) 'storagePlugin': storagePlugin!.toJson(),
    if (storageLost != null) 'storageLost': storageLost!,
  };
}

enum ServerChangeKind {
  update('update'),
  back('back');

  const ServerChangeKind(this.wire);
  final String wire;

  static ServerChangeKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ServerChangeKind: $value'),
  );

  String toJson() => wire;
}

enum ServerChangeState {
  asked('asked'),
  preparing('preparing'),
  trying('trying'),
  backingUp('backingUp'),
  restarting('restarting'),
  checking('checking'),
  done('done'),
  wentBack('wentBack'),
  refused('refused');

  const ServerChangeState(this.wire);
  final String wire;

  static ServerChangeState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ServerChangeState: $value'),
  );

  String toJson() => wire;
}

final class ServerChange {
  const ServerChange({
    required this.kind,
    required this.version,
    required this.state,
    required this.percent,
    required this.automatic,
    required this.at,
    this.problem,
  });

  factory ServerChange.fromJson(Json json) => ServerChange(
    kind: switch (json['kind']) {
      final v? => ServerChangeKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    state: switch (json['state']) {
      final v? => ServerChangeState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    percent: switch (json['percent']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('percent'),
    },
    automatic: switch (json['automatic']) {
      final v? => v as bool,
      _ => throw const FormatException('automatic'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => ServerFault.fromJson(v as Json),
    },
  );

  final ServerChangeKind kind;
  final String version;
  final ServerChangeState state;
  final int percent;
  final bool automatic;
  final int at;
  final ServerFault? problem;

  Json toJson() => {
    'kind': kind.toJson(),
    'version': version,
    'state': state.toJson(),
    'percent': percent,
    'automatic': automatic,
    'at': at,
    if (problem != null) 'problem': problem!.toJson(),
  };
}

final class ServerDiagnostics {
  const ServerDiagnostics({
    required this.problems,
    required this.timings,
    required this.records,
    required this.bytes,
    required this.paused,
    required this.developmentReaders,
    this.collector,
  });

  factory ServerDiagnostics.fromJson(Json json) => ServerDiagnostics(
    problems: switch (json['problems']) {
      final v? => [
        for (final e in v as List) ServerProblem.fromJson(e as Json),
      ],
      _ => throw const FormatException('problems'),
    },
    timings: switch (json['timings']) {
      final v? => [for (final e in v as List) ServerTiming.fromJson(e as Json)],
      _ => throw const FormatException('timings'),
    },
    records: switch (json['records']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('records'),
    },
    bytes: switch (json['bytes']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('bytes'),
    },
    paused: switch (json['paused']) {
      final v? => v as bool,
      _ => throw const FormatException('paused'),
    },
    developmentReaders: switch (json['developmentReaders']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('developmentReaders'),
    },
    collector: switch (json['collector']) {
      null => null,
      final v => TelemetryCollector.fromJson(v as Json),
    },
  );

  final List<ServerProblem> problems;
  final List<ServerTiming> timings;
  final int records;
  final int bytes;
  final bool paused;
  final List<String> developmentReaders;
  final TelemetryCollector? collector;

  Json toJson() => {
    'problems': [for (final e in problems) e.toJson()],
    'timings': [for (final e in timings) e.toJson()],
    'records': records,
    'bytes': bytes,
    'paused': paused,
    'developmentReaders': developmentReaders,
    if (collector != null) 'collector': collector!.toJson(),
  };
}

final class ServerFault {
  const ServerFault({
    required this.code,
    required this.cause,
    required this.needsPerson,
  });

  factory ServerFault.fromJson(Json json) => ServerFault(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    cause: switch (json['cause']) {
      final v? => v as String,
      _ => throw const FormatException('cause'),
    },
    needsPerson: switch (json['needsPerson']) {
      final v? => v as bool,
      _ => throw const FormatException('needsPerson'),
    },
  );

  final String code;
  final String cause;
  final bool needsPerson;

  Json toJson() => {'code': code, 'cause': cause, 'needsPerson': needsPerson};
}

final class ServerGlance {
  const ServerGlance({
    required this.alerts,
    required this.setAside,
    required this.messages,
    required this.people,
    required this.invited,
    required this.devices,
    required this.books,
    required this.musicFolders,
    required this.plugins,
    required this.backups,
    required this.clock,
  });

  factory ServerGlance.fromJson(Json json) => ServerGlance(
    alerts: switch (json['alerts']) {
      final v? => [for (final e in v as List) ServerAlert.fromJson(e as Json)],
      _ => throw const FormatException('alerts'),
    },
    setAside: switch (json['setAside']) {
      final v? => [for (final e in v as List) ServerAlert.fromJson(e as Json)],
      _ => throw const FormatException('setAside'),
    },
    messages: switch (json['messages']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('messages'),
    },
    people: switch (json['people']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('people'),
    },
    invited: switch (json['invited']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('invited'),
    },
    devices: switch (json['devices']) {
      null => null,
      final v => (v as num).toInt(),
    },
    books: switch (json['books']) {
      null => null,
      final v => (v as num).toInt(),
    },
    musicFolders: switch (json['musicFolders']) {
      null => null,
      final v => (v as num).toInt(),
    },
    plugins: switch (json['plugins']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('plugins'),
    },
    backups: switch (json['backups']) {
      final v? => ServerGlanceBackups.fromJson(v as Json),
      _ => throw const FormatException('backups'),
    },
    clock: switch (json['clock']) {
      final v? => ServerGlanceClock.fromJson(v as Json),
      _ => throw const FormatException('clock'),
    },
  );

  final List<ServerAlert> alerts;
  final List<ServerAlert> setAside;
  final int messages;
  final int people;
  final int invited;
  final int? devices;
  final int? books;
  final int? musicFolders;
  final int plugins;
  final ServerGlanceBackups backups;
  final ServerGlanceClock clock;

  Json toJson() => {
    'alerts': [for (final e in alerts) e.toJson()],
    'setAside': [for (final e in setAside) e.toJson()],
    'messages': messages,
    'people': people,
    'invited': invited,
    'devices': devices == null ? null : devices!,
    'books': books == null ? null : books!,
    'musicFolders': musicFolders == null ? null : musicFolders!,
    'plugins': plugins,
    'backups': backups.toJson(),
    'clock': clock.toJson(),
  };
}

final class ServerGlanceBackups {
  const ServerGlanceBackups({
    required this.running,
    required this.last,
    required this.next,
    required this.missedNights,
  });

  factory ServerGlanceBackups.fromJson(Json json) => ServerGlanceBackups(
    running: switch (json['running']) {
      final v? => v as bool,
      _ => throw const FormatException('running'),
    },
    last: switch (json['last']) {
      null => null,
      final v => (v as num).toInt(),
    },
    next: switch (json['next']) {
      null => null,
      final v => (v as num).toInt(),
    },
    missedNights: switch (json['missedNights']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final bool running;
  final int? last;
  final int? next;
  final int? missedNights;

  Json toJson() => {
    'running': running,
    'last': last == null ? null : last!,
    'next': next == null ? null : next!,
    'missedNights': missedNights == null ? null : missedNights!,
  };
}

final class ServerGlanceClock {
  const ServerGlanceClock({
    required this.now,
    required this.zone,
    required this.offset,
  });

  factory ServerGlanceClock.fromJson(Json json) => ServerGlanceClock(
    now: switch (json['now']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('now'),
    },
    zone: switch (json['zone']) {
      null => null,
      final v => v as String,
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
  );

  final int now;
  final String? zone;
  final int offset;

  Json toJson() => {
    'now': now,
    'zone': zone == null ? null : zone!,
    'offset': offset,
  };
}

final class ServerHealth {
  const ServerHealth({
    required this.cpuPercent,
    required this.memoryPercent,
    required this.diskPercent,
    required this.diskUsedBytes,
    required this.diskTotalBytes,
  });

  factory ServerHealth.fromJson(Json json) => ServerHealth(
    cpuPercent: switch (json['cpuPercent']) {
      null => null,
      final v => (v as num).toInt(),
    },
    memoryPercent: switch (json['memoryPercent']) {
      null => null,
      final v => (v as num).toInt(),
    },
    diskPercent: switch (json['diskPercent']) {
      null => null,
      final v => (v as num).toInt(),
    },
    diskUsedBytes: switch (json['diskUsedBytes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    diskTotalBytes: switch (json['diskTotalBytes']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int? cpuPercent;
  final int? memoryPercent;
  final int? diskPercent;
  final int? diskUsedBytes;
  final int? diskTotalBytes;

  Json toJson() => {
    'cpuPercent': cpuPercent == null ? null : cpuPercent!,
    'memoryPercent': memoryPercent == null ? null : memoryPercent!,
    'diskPercent': diskPercent == null ? null : diskPercent!,
    'diskUsedBytes': diskUsedBytes == null ? null : diskUsedBytes!,
    'diskTotalBytes': diskTotalBytes == null ? null : diskTotalBytes!,
  };
}

enum ServerJobState {
  queued('queued'),
  running('running'),
  paused('paused'),
  failed('failed'),
  done('done'),
  cancelled('cancelled');

  const ServerJobState(this.wire);
  final String wire;

  static ServerJobState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ServerJobState: $value'),
  );

  String toJson() => wire;
}

enum ServerJobActionsItem {
  pause('pause'),
  resume('resume'),
  cancel('cancel'),
  up('up'),
  down('down');

  const ServerJobActionsItem(this.wire);
  final String wire;

  static ServerJobActionsItem fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ServerJobActionsItem: $value'),
  );

  String toJson() => wire;
}

final class ServerJob {
  const ServerJob({
    required this.id,
    required this.kind,
    required this.title,
    this.reader,
    required this.state,
    required this.done,
    this.total,
    this.etaSeconds,
    this.failure,
    this.advice,
    this.actions,
    required this.createdAt,
    this.startedAt,
    this.finishedAt,
  });

  factory ServerJob.fromJson(Json json) => ServerJob(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    reader: switch (json['reader']) {
      null => null,
      final v => v as String,
    },
    state: switch (json['state']) {
      final v? => ServerJobState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    done: switch (json['done']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('done'),
    },
    total: switch (json['total']) {
      null => null,
      final v => (v as num).toInt(),
    },
    etaSeconds: switch (json['etaSeconds']) {
      null => null,
      final v => (v as num).toInt(),
    },
    failure: switch (json['failure']) {
      null => null,
      final v => v as String,
    },
    advice: switch (json['advice']) {
      null => null,
      final v => v as String,
    },
    actions: switch (json['actions']) {
      null => null,
      final v => [for (final e in v as List) ServerJobActionsItem.fromJson(e)],
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    startedAt: switch (json['startedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    finishedAt: switch (json['finishedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String id;
  final String kind;
  final String title;
  final String? reader;
  final ServerJobState state;
  final int done;
  final int? total;
  final int? etaSeconds;
  final String? failure;
  final String? advice;
  final List<ServerJobActionsItem>? actions;
  final int createdAt;
  final int? startedAt;
  final int? finishedAt;

  Json toJson() => {
    'id': id,
    'kind': kind,
    'title': title,
    if (reader != null) 'reader': reader!,
    'state': state.toJson(),
    'done': done,
    if (total != null) 'total': total!,
    if (etaSeconds != null) 'etaSeconds': etaSeconds!,
    if (failure != null) 'failure': failure!,
    if (advice != null) 'advice': advice!,
    if (actions != null) 'actions': [for (final e in actions!) e.toJson()],
    'createdAt': createdAt,
    if (startedAt != null) 'startedAt': startedAt!,
    if (finishedAt != null) 'finishedAt': finishedAt!,
  };
}

final class ServerJobs {
  const ServerJobs({required this.jobs});

  factory ServerJobs.fromJson(Json json) => ServerJobs(
    jobs: switch (json['jobs']) {
      final v? => [for (final e in v as List) ServerJob.fromJson(e as Json)],
      _ => throw const FormatException('jobs'),
    },
  );

  final List<ServerJob> jobs;

  Json toJson() => {
    'jobs': [for (final e in jobs) e.toJson()],
  };
}

final class ServerProblem {
  const ServerProblem({
    required this.id,
    required this.text,
    required this.kind,
    required this.severity,
    required this.count,
    required this.first,
    required this.last,
    this.device,
    this.reader,
  });

  factory ServerProblem.fromJson(Json json) => ServerProblem(
    id: switch (json['id']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('id'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    severity: switch (json['severity']) {
      final v? => v as String,
      _ => throw const FormatException('severity'),
    },
    count: switch (json['count']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('count'),
    },
    first: switch (json['first']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('first'),
    },
    last: switch (json['last']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('last'),
    },
    device: switch (json['device']) {
      null => null,
      final v => v as String,
    },
    reader: switch (json['reader']) {
      null => null,
      final v => v as String,
    },
  );

  final int id;
  final String text;
  final String kind;
  final String severity;
  final int count;
  final int first;
  final int last;
  final String? device;
  final String? reader;

  Json toJson() => {
    'id': id,
    'text': text,
    'kind': kind,
    'severity': severity,
    'count': count,
    'first': first,
    'last': last,
    if (device != null) 'device': device!,
    if (reader != null) 'reader': reader!,
  };
}

final class ServerProblemDetail {
  const ServerProblemDetail({
    required this.problem,
    required this.codes,
    required this.places,
    this.appVersion,
    this.system,
    this.model,
    required this.serverVersion,
    required this.before,
  });

  factory ServerProblemDetail.fromJson(Json json) => ServerProblemDetail(
    problem: switch (json['problem']) {
      final v? => ServerProblem.fromJson(v as Json),
      _ => throw const FormatException('problem'),
    },
    codes: switch (json['codes']) {
      final v? => [for (final e in v as List) ProblemCode.fromJson(e as Json)],
      _ => throw const FormatException('codes'),
    },
    places: switch (json['places']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('places'),
    },
    appVersion: switch (json['appVersion']) {
      null => null,
      final v => v as String,
    },
    system: switch (json['system']) {
      null => null,
      final v => v as String,
    },
    model: switch (json['model']) {
      null => null,
      final v => v as String,
    },
    serverVersion: switch (json['serverVersion']) {
      final v? => v as String,
      _ => throw const FormatException('serverVersion'),
    },
    before: switch (json['before']) {
      final v? => [for (final e in v as List) ProblemStep.fromJson(e as Json)],
      _ => throw const FormatException('before'),
    },
  );

  final ServerProblem problem;
  final List<ProblemCode> codes;
  final List<String> places;
  final String? appVersion;
  final String? system;
  final String? model;
  final String serverVersion;
  final List<ProblemStep> before;

  Json toJson() => {
    'problem': problem.toJson(),
    'codes': [for (final e in codes) e.toJson()],
    'places': places,
    if (appVersion != null) 'appVersion': appVersion!,
    if (system != null) 'system': system!,
    if (model != null) 'model': model!,
    'serverVersion': serverVersion,
    'before': [for (final e in before) e.toJson()],
  };
}

final class ServerRelease {
  const ServerRelease({
    required this.version,
    required this.build,
    this.localBuild,
  });

  factory ServerRelease.fromJson(Json json) => ServerRelease(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
    build: switch (json['build']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('build'),
    },
    localBuild: switch (json['localBuild']) {
      null => null,
      final v => v as bool,
    },
  );

  final String version;
  final int build;
  final bool? localBuild;

  Json toJson() => {
    'version': version,
    'build': build,
    if (localBuild != null) 'localBuild': localBuild!,
  };
}

final class ServerSettingsReaderOpenCode {
  const ServerSettingsReaderOpenCode({
    this.on = false,
    this.freeModel = 'meta/muse-ember-1.1:free',
    this.fixed,
  });

  factory ServerSettingsReaderOpenCode.fromJson(Json json) =>
      ServerSettingsReaderOpenCode(
        on: switch (json['on']) {
          null => false,
          final v => v as bool,
        },
        freeModel: switch (json['freeModel']) {
          null => 'meta/muse-ember-1.1:free',
          final v => v as String,
        },
        fixed: switch (json['fixed']) {
          null => null,
          final v => v as bool,
        },
      );

  final bool on;
  final String freeModel;
  final bool? fixed;

  Json toJson() => {
    'on': on,
    'freeModel': freeModel,
    if (fixed != null) 'fixed': fixed!,
  };
}

final class ServerSettings {
  const ServerSettings({
    this.signInCovers = true,
    this.name_ = 'Home Library',
    this.offlineCacheGb = 5,
    this.offlineCacheUsed,
    this.lending = true,
    this.claudeReaders = false,
    this.claudeOffered = false,
    this.codexOperator = false,
    this.codexOperatorName,
    this.codexOffered,
    this.readerOpenCode,
    this.codexVoice = false,
  });

  factory ServerSettings.fromJson(Json json) => ServerSettings(
    signInCovers: switch (json['signInCovers']) {
      null => true,
      final v => v as bool,
    },
    name_: switch (json['name']) {
      null => 'Home Library',
      final v => v as String,
    },
    offlineCacheGb: switch (json['offlineCacheGb']) {
      null => 5,
      final v => (v as num).toInt(),
    },
    offlineCacheUsed: switch (json['offlineCacheUsed']) {
      null => null,
      final v => (v as num).toInt(),
    },
    lending: switch (json['lending']) {
      null => true,
      final v => v as bool,
    },
    claudeReaders: switch (json['claudeReaders']) {
      null => false,
      final v => v as bool,
    },
    claudeOffered: switch (json['claudeOffered']) {
      null => false,
      final v => v as bool,
    },
    codexOperator: switch (json['codexOperator']) {
      null => false,
      final v => v as bool,
    },
    codexOperatorName: switch (json['codexOperatorName']) {
      null => null,
      final v => v as String,
    },
    codexOffered: switch (json['codexOffered']) {
      null => null,
      final v => v as bool,
    },
    readerOpenCode: switch (json['readerOpenCode']) {
      null => null,
      final v => ServerSettingsReaderOpenCode.fromJson(v as Json),
    },
    codexVoice: switch (json['codexVoice']) {
      null => false,
      final v => v as bool,
    },
  );

  final bool signInCovers;
  final String name_;
  final int offlineCacheGb;
  final int? offlineCacheUsed;
  final bool lending;
  final bool claudeReaders;
  final bool claudeOffered;
  final bool codexOperator;
  final String? codexOperatorName;
  final bool? codexOffered;
  final ServerSettingsReaderOpenCode? readerOpenCode;
  final bool codexVoice;

  Json toJson() => {
    'signInCovers': signInCovers,
    'name': name_,
    'offlineCacheGb': offlineCacheGb,
    if (offlineCacheUsed != null) 'offlineCacheUsed': offlineCacheUsed!,
    'lending': lending,
    'claudeReaders': claudeReaders,
    'claudeOffered': claudeOffered,
    'codexOperator': codexOperator,
    if (codexOperatorName != null) 'codexOperatorName': codexOperatorName!,
    if (codexOffered != null) 'codexOffered': codexOffered!,
    if (readerOpenCode != null) 'readerOpenCode': readerOpenCode!.toJson(),
    'codexVoice': codexVoice,
  };
}

final class ServerTiming {
  const ServerTiming({
    required this.metric,
    required this.what,
    required this.count,
    required this.failed,
    required this.averageMs,
    required this.longestMs,
  });

  factory ServerTiming.fromJson(Json json) => ServerTiming(
    metric: switch (json['metric']) {
      final v? => v as String,
      _ => throw const FormatException('metric'),
    },
    what: switch (json['what']) {
      final v? => v as String,
      _ => throw const FormatException('what'),
    },
    count: switch (json['count']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('count'),
    },
    failed: switch (json['failed']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('failed'),
    },
    averageMs: switch (json['averageMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('averageMs'),
    },
    longestMs: switch (json['longestMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('longestMs'),
    },
  );

  final String metric;
  final String what;
  final int count;
  final int failed;
  final int averageMs;
  final int longestMs;

  Json toJson() => {
    'metric': metric,
    'what': what,
    'count': count,
    'failed': failed,
    'averageMs': averageMs,
    'longestMs': longestMs,
  };
}

enum ServerUpdateInstall {
  container('container'),
  nix('nix'),
  managed('managed'),
  other('other');

  const ServerUpdateInstall(this.wire);
  final String wire;

  static ServerUpdateInstall fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ServerUpdateInstall: $value'),
  );

  String toJson() => wire;
}

final class ServerUpdate {
  const ServerUpdate({
    required this.current,
    this.latest,
    required this.newer,
    this.notes,
    required this.checks,
    this.checkedAt,
    required this.install,
    required this.whatsNew,
    this.automatic,
    this.back,
    this.change,
  });

  factory ServerUpdate.fromJson(Json json) => ServerUpdate(
    current: switch (json['current']) {
      final v? => v as String,
      _ => throw const FormatException('current'),
    },
    latest: switch (json['latest']) {
      null => null,
      final v => v as String,
    },
    newer: switch (json['newer']) {
      final v? => v as bool,
      _ => throw const FormatException('newer'),
    },
    notes: switch (json['notes']) {
      null => null,
      final v => v as String,
    },
    checks: switch (json['checks']) {
      final v? => v as bool,
      _ => throw const FormatException('checks'),
    },
    checkedAt: switch (json['checkedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    install: switch (json['install']) {
      final v? => ServerUpdateInstall.fromJson(v),
      _ => throw const FormatException('install'),
    },
    whatsNew: switch (json['whatsNew']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('whatsNew'),
    },
    automatic: switch (json['automatic']) {
      null => null,
      final v => v as bool,
    },
    back: switch (json['back']) {
      null => null,
      final v => ServerBack.fromJson(v as Json),
    },
    change: switch (json['change']) {
      null => null,
      final v => ServerChange.fromJson(v as Json),
    },
  );

  final String current;
  final String? latest;
  final bool newer;
  final String? notes;
  final bool checks;
  final int? checkedAt;
  final ServerUpdateInstall install;
  final List<String> whatsNew;
  final bool? automatic;
  final ServerBack? back;
  final ServerChange? change;

  Json toJson() => {
    'current': current,
    if (latest != null) 'latest': latest!,
    'newer': newer,
    if (notes != null) 'notes': notes!,
    'checks': checks,
    if (checkedAt != null) 'checkedAt': checkedAt!,
    'install': install.toJson(),
    'whatsNew': whatsNew,
    if (automatic != null) 'automatic': automatic!,
    if (back != null) 'back': back!.toJson(),
    if (change != null) 'change': change!.toJson(),
  };
}

final class ServerVersionChoice {
  const ServerVersionChoice({required this.version});

  factory ServerVersionChoice.fromJson(Json json) => ServerVersionChoice(
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
  );

  final String version;

  Json toJson() => {'version': version};
}

final class SessionState {
  const SessionState({required this.state});

  factory SessionState.fromJson(Json json) => SessionState(
    state: switch (json['state']) {
      final v? => SessionStatus.fromJson(v),
      _ => throw const FormatException('state'),
    },
  );

  final SessionStatus state;

  Json toJson() => {'state': state.toJson()};
}

enum SessionStatus {
  signedIn('signed_in'),
  signedOut('signed_out'),
  signedOutRemotely('signed_out_remotely');

  const SessionStatus(this.wire);
  final String wire;

  static SessionStatus fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown SessionStatus: $value'),
  );

  String toJson() => wire;
}

final class SettingInfo {
  const SettingInfo({required this.spec, required this.isSet, this.value});

  factory SettingInfo.fromJson(Json json) => SettingInfo(
    spec: switch (json['spec']) {
      final v? => SettingSpec.fromJson(v as Json),
      _ => throw const FormatException('spec'),
    },
    isSet: switch (json['isSet']) {
      final v? => v as bool,
      _ => throw const FormatException('isSet'),
    },
    value: switch (json['value']) {
      null => null,
      final v => v as String,
    },
  );

  final SettingSpec spec;
  final bool isSet;
  final String? value;

  Json toJson() => {
    'spec': spec.toJson(),
    'isSet': isSet,
    if (value != null) 'value': value!,
  };
}

final class SettingSpec {
  const SettingSpec({
    required this.key,
    required this.label,
    this.type,
    this.required,
    this.help,
  });

  factory SettingSpec.fromJson(Json json) => SettingSpec(
    key: switch (json['key']) {
      final v? => v as String,
      _ => throw const FormatException('key'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
    type: switch (json['type']) {
      null => null,
      final v => SettingType.fromJson(v),
    },
    required: switch (json['required']) {
      null => null,
      final v => v as bool,
    },
    help: switch (json['help']) {
      null => null,
      final v => v as String,
    },
  );

  final String key;
  final String label;
  final SettingType? type;
  final bool? required;
  final String? help;

  Json toJson() => {
    'key': key,
    'label': label,
    if (type != null) 'type': type!.toJson(),
    if (required != null) 'required': required!,
    if (help != null) 'help': help!,
  };
}

enum SettingType {
  text('TEXT'),
  secret('SECRET'),
  boolean('BOOLEAN');

  const SettingType(this.wire);
  final String wire;

  static SettingType fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown SettingType: $value'),
  );

  String toJson() => wire;
}

final class SettingsChange {
  const SettingsChange({required this.values_});

  factory SettingsChange.fromJson(Json json) => SettingsChange(
    values_: switch (json['values']) {
      final v? => {
        for (final e in (v as Map).entries) e.key as String: e.value as String,
      },
      _ => throw const FormatException('values'),
    },
  );

  final Map<String, String> values_;

  Json toJson() => {'values': values_};
}

final class SetupChange {
  const SetupChange({this.step, required this.action});

  factory SetupChange.fromJson(Json json) => SetupChange(
    step: switch (json['step']) {
      null => null,
      final v => v as Object,
    },
    action: switch (json['action']) {
      final v? => v as Object,
      _ => throw const FormatException('action'),
    },
  );

  final Object? step;
  final Object action;

  Json toJson() => {if (step != null) 'step': step!, 'action': action};
}

final class SetupFound {
  const SetupFound({this.libraries, this.books, this.titles});

  factory SetupFound.fromJson(Json json) => SetupFound(
    libraries: switch (json['libraries']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    books: switch (json['books']) {
      null => null,
      final v => (v as num).toInt(),
    },
    titles: switch (json['titles']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final List<String>? libraries;
  final int? books;
  final List<String>? titles;

  Json toJson() => {
    if (libraries != null) 'libraries': libraries!,
    if (books != null) 'books': books!,
    if (titles != null) 'titles': titles!,
  };
}

final class SetupProgress {
  const SetupProgress({
    required this.steps,
    this.next,
    this.ai,
    this.key,
    this.found,
    this.readers,
    this.invitations,
    this.dismissed,
    this.finished,
  });

  factory SetupProgress.fromJson(Json json) => SetupProgress(
    steps: switch (json['steps']) {
      final v? => [for (final e in v as List) SetupStep.fromJson(e as Json)],
      _ => throw const FormatException('steps'),
    },
    next: switch (json['next']) {
      null => null,
      final v => v as String,
    },
    ai: switch (json['ai']) {
      null => null,
      final v => v as Object,
    },
    key: switch (json['key']) {
      null => null,
      final v => v as Object,
    },
    found: switch (json['found']) {
      null => null,
      final v => SetupFound.fromJson(v as Json),
    },
    readers: switch (json['readers']) {
      null => null,
      final v => (v as num).toInt(),
    },
    invitations: switch (json['invitations']) {
      null => null,
      final v => (v as num).toInt(),
    },
    dismissed: switch (json['dismissed']) {
      null => null,
      final v => v as bool,
    },
    finished: switch (json['finished']) {
      null => null,
      final v => v as bool,
    },
  );

  final List<SetupStep> steps;
  final String? next;
  final Object? ai;
  final Object? key;
  final SetupFound? found;
  final int? readers;
  final int? invitations;
  final bool? dismissed;
  final bool? finished;

  Json toJson() => {
    'steps': [for (final e in steps) e.toJson()],
    if (next != null) 'next': next!,
    if (ai != null) 'ai': ai!,
    if (key != null) 'key': key!,
    if (found != null) 'found': found!.toJson(),
    if (readers != null) 'readers': readers!,
    if (invitations != null) 'invitations': invitations!,
    if (dismissed != null) 'dismissed': dismissed!,
    if (finished != null) 'finished': finished!,
  };
}

enum SetupStatusState {
  claimRequired('claim_required'),
  ownerExists('owner_exists'),
  ownerReady('owner_ready');

  const SetupStatusState(this.wire);
  final String wire;

  static SetupStatusState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown SetupStatusState: $value'),
  );

  String toJson() => wire;
}

final class SetupStatus {
  const SetupStatus({required this.state, this.codeCommand});

  factory SetupStatus.fromJson(Json json) => SetupStatus(
    state: switch (json['state']) {
      final v? => SetupStatusState.fromJson(v),
      _ => throw const FormatException('state'),
    },
    codeCommand: switch (json['codeCommand']) {
      null => null,
      final v => v as String,
    },
  );

  final SetupStatusState state;
  final String? codeCommand;

  Json toJson() => {
    'state': state.toJson(),
    if (codeCommand != null) 'codeCommand': codeCommand!,
  };
}

final class SetupStep {
  const SetupStep({required this.id, required this.state});

  factory SetupStep.fromJson(Json json) => SetupStep(
    id: switch (json['id']) {
      final v? => v as Object,
      _ => throw const FormatException('id'),
    },
    state: switch (json['state']) {
      final v? => v as Object,
      _ => throw const FormatException('state'),
    },
  );

  final Object id;
  final Object state;

  Json toJson() => {'id': id, 'state': state};
}

final class SharedBook {
  const SharedBook({
    required this.title,
    this.by,
    required this.addedAt,
    required this.stays,
  });

  factory SharedBook.fromJson(Json json) => SharedBook(
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    by: switch (json['by']) {
      null => null,
      final v => v as String,
    },
    addedAt: switch (json['addedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('addedAt'),
    },
    stays: switch (json['stays']) {
      final v? => v as bool,
      _ => throw const FormatException('stays'),
    },
  );

  final String title;
  final String? by;
  final int addedAt;
  final bool stays;

  Json toJson() => {
    'title': title,
    if (by != null) 'by': by!,
    'addedAt': addedAt,
    'stays': stays,
  };
}

enum SharedCommandAction {
  play('play'),
  heartbeat('heartbeat'),
  pause('pause'),
  offer('offer'),
  cancelOffer('cancel_offer'),
  accept('accept'),
  reclaim('reclaim'),
  finish('finish'),
  next('next'),
  speed('speed');

  const SharedCommandAction(this.wire);
  final String wire;

  static SharedCommandAction fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown SharedCommandAction: $value'),
  );

  String toJson() => wire;
}

final class SharedCommand {
  const SharedCommand({
    required this.epoch,
    required this.revision,
    required this.operationId,
    required this.action,
    this.offset,
    this.observedEnd,
    this.wpm,
  });

  factory SharedCommand.fromJson(Json json) => SharedCommand(
    epoch: switch (json['epoch']) {
      final v? => v as String,
      _ => throw const FormatException('epoch'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    action: switch (json['action']) {
      final v? => SharedCommandAction.fromJson(v),
      _ => throw const FormatException('action'),
    },
    offset: switch (json['offset']) {
      null => null,
      final v => (v as num).toInt(),
    },
    observedEnd: switch (json['observedEnd']) {
      null => null,
      final v => (v as num).toInt(),
    },
    wpm: switch (json['wpm']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String epoch;
  final int revision;
  final String operationId;
  final SharedCommandAction action;
  final int? offset;
  final int? observedEnd;
  final int? wpm;

  Json toJson() => {
    'epoch': epoch,
    'revision': revision,
    'operationId': operationId,
    'action': action.toJson(),
    if (offset != null) 'offset': offset!,
    if (observedEnd != null) 'observedEnd': observedEnd!,
    if (wpm != null) 'wpm': wpm!,
  };
}

final class SharedReply {
  const SharedReply({required this.acceptedRevision, required this.snapshot});

  factory SharedReply.fromJson(Json json) => SharedReply(
    acceptedRevision: switch (json['acceptedRevision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('acceptedRevision'),
    },
    snapshot: switch (json['snapshot']) {
      final v? => SharedSnapshot.fromJson(v as Json),
      _ => throw const FormatException('snapshot'),
    },
  );

  final int acceptedRevision;
  final SharedSnapshot snapshot;

  Json toJson() => {
    'acceptedRevision': acceptedRevision,
    'snapshot': snapshot.toJson(),
  };
}

enum SharedSnapshotWriter {
  web('web'),
  tv('tv');

  const SharedSnapshotWriter(this.wire);
  final String wire;

  static SharedSnapshotWriter fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown SharedSnapshotWriter: $value'),
  );

  String toJson() => wire;
}

enum SharedSnapshotPending {
  web('web'),
  tv('tv');

  const SharedSnapshotPending(this.wire);
  final String wire;

  static SharedSnapshotPending fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown SharedSnapshotPending: $value'),
  );

  String toJson() => wire;
}

final class SharedSnapshot {
  const SharedSnapshot({
    required this.sessionId,
    required this.deviceId,
    required this.title,
    required this.href,
    required this.offset,
    required this.wpm,
    required this.playing,
    required this.startedAt,
    required this.writer,
    required this.epoch,
    required this.revision,
    required this.pending,
    required this.leaseUntil,
    required this.serverTime,
    required this.hasNext,
  });

  factory SharedSnapshot.fromJson(Json json) => SharedSnapshot(
    sessionId: switch (json['sessionId']) {
      final v? => v as String,
      _ => throw const FormatException('sessionId'),
    },
    deviceId: switch (json['deviceId']) {
      final v? => v as String,
      _ => throw const FormatException('deviceId'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    wpm: switch (json['wpm']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('wpm'),
    },
    playing: switch (json['playing']) {
      final v? => v as bool,
      _ => throw const FormatException('playing'),
    },
    startedAt: switch (json['startedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('startedAt'),
    },
    writer: switch (json['writer']) {
      final v? => SharedSnapshotWriter.fromJson(v),
      _ => throw const FormatException('writer'),
    },
    epoch: switch (json['epoch']) {
      final v? => v as String,
      _ => throw const FormatException('epoch'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    pending: switch (json['pending']) {
      null => null,
      final v => SharedSnapshotPending.fromJson(v),
    },
    leaseUntil: switch (json['leaseUntil']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('leaseUntil'),
    },
    serverTime: switch (json['serverTime']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('serverTime'),
    },
    hasNext: switch (json['hasNext']) {
      final v? => v as bool,
      _ => throw const FormatException('hasNext'),
    },
  );

  final String sessionId;
  final String deviceId;
  final String title;
  final String href;
  final int offset;
  final int wpm;
  final bool playing;
  final int startedAt;
  final SharedSnapshotWriter writer;
  final String epoch;
  final int revision;
  final SharedSnapshotPending? pending;
  final int leaseUntil;
  final int serverTime;
  final bool hasNext;

  Json toJson() => {
    'sessionId': sessionId,
    'deviceId': deviceId,
    'title': title,
    'href': href,
    'offset': offset,
    'wpm': wpm,
    'playing': playing,
    'startedAt': startedAt,
    'writer': writer.toJson(),
    'epoch': epoch,
    'revision': revision,
    'pending': pending == null ? null : pending!.toJson(),
    'leaseUntil': leaseUntil,
    'serverTime': serverTime,
    'hasNext': hasNext,
  };
}

final class SharedStart {
  const SharedStart({
    required this.deviceId,
    required this.href,
    required this.offset,
    required this.wpm,
  });

  factory SharedStart.fromJson(Json json) => SharedStart(
    deviceId: switch (json['deviceId']) {
      final v? => v as String,
      _ => throw const FormatException('deviceId'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
    wpm: switch (json['wpm']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('wpm'),
    },
  );

  final String deviceId;
  final String href;
  final int offset;
  final int wpm;

  Json toJson() => {
    'deviceId': deviceId,
    'href': href,
    'offset': offset,
    'wpm': wpm,
  };
}

final class SharedText {
  const SharedText({
    required this.sessionId,
    required this.href,
    required this.text,
    required this.sha256,
  });

  factory SharedText.fromJson(Json json) => SharedText(
    sessionId: switch (json['sessionId']) {
      final v? => v as String,
      _ => throw const FormatException('sessionId'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    sha256: switch (json['sha256']) {
      final v? => v as String,
      _ => throw const FormatException('sha256'),
    },
  );

  final String sessionId;
  final String href;
  final String text;
  final String sha256;

  Json toJson() => {
    'sessionId': sessionId,
    'href': href,
    'text': text,
    'sha256': sha256,
  };
}

final class Shelf {
  const Shelf({
    required this.libraries,
    required this.books,
    required this.nextCursor,
    this.total,
    this.counts,
    this.syncing,
    this.arriving,
    this.arrivingFrom,
    this.silentForAWhile,
    this.letters,
  });

  factory Shelf.fromJson(Json json) => Shelf(
    libraries: switch (json['libraries']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('libraries'),
    },
    books: switch (json['books']) {
      final v? => [for (final e in v as List) ShelfBook.fromJson(e as Json)],
      _ => throw const FormatException('books'),
    },
    nextCursor: switch (json['nextCursor']) {
      null => null,
      final v => v as String,
    },
    total: switch (json['total']) {
      null => null,
      final v => (v as num).toInt(),
    },
    counts: switch (json['counts']) {
      null => null,
      final v => ShelfCounts.fromJson(v as Json),
    },
    syncing: switch (json['syncing']) {
      null => null,
      final v => CatalogProgress.fromJson(v as Json),
    },
    arriving: switch (json['arriving']) {
      null => null,
      final v => Arriving.fromJson(v),
    },
    arrivingFrom: switch (json['arrivingFrom']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    silentForAWhile: switch (json['silentForAWhile']) {
      null => null,
      final v => v as bool,
    },
    letters: switch (json['letters']) {
      null => null,
      final v => [for (final e in v as List) LetterAt.fromJson(e as Json)],
    },
  );

  final List<String> libraries;
  final List<ShelfBook> books;
  final String? nextCursor;
  final int? total;
  final ShelfCounts? counts;
  final CatalogProgress? syncing;
  final Arriving? arriving;
  final List<String>? arrivingFrom;
  final bool? silentForAWhile;
  final List<LetterAt>? letters;

  Json toJson() => {
    'libraries': libraries,
    'books': [for (final e in books) e.toJson()],
    'nextCursor': nextCursor == null ? null : nextCursor!,
    if (total != null) 'total': total!,
    if (counts != null) 'counts': counts!.toJson(),
    if (syncing != null) 'syncing': syncing!.toJson(),
    if (arriving != null) 'arriving': arriving!.toJson(),
    if (arrivingFrom != null) 'arrivingFrom': arrivingFrom!,
    if (silentForAWhile != null) 'silentForAWhile': silentForAWhile!,
    if (letters != null) 'letters': [for (final e in letters!) e.toJson()],
  };
}

enum ShelfBookStatus {
  unread('unread'),
  reading('reading'),
  finished('finished');

  const ShelfBookStatus(this.wire);
  final String wire;

  static ShelfBookStatus fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ShelfBookStatus: $value'),
  );

  String toJson() => wire;
}

enum ShelfBookRating {
  loved('loved'),
  liked('liked'),
  not('not');

  const ShelfBookRating(this.wire);
  final String wire;

  static ShelfBookRating fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ShelfBookRating: $value'),
  );

  String toJson() => wire;
}

enum ShelfBookCoverState {
  none('none'),
  replaced('replaced'),
  original('original');

  const ShelfBookCoverState(this.wire);
  final String wire;

  static ShelfBookCoverState fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ShelfBookCoverState: $value'),
  );

  String toJson() => wire;
}

final class ShelfBook {
  const ShelfBook({
    required this.id,
    required this.title,
    required this.library,
    this.author,
    this.progressPercent,
    this.series,
    this.seriesId,
    this.number,
    this.year,
    this.status,
    this.words,
    this.wordsLeft,
    this.rating,
    this.finishedAt,
    this.authors,
    this.firstPublished,
    this.recording,
    this.coverState,
    this.startedIn,
    this.estimate,
    this.summary,
    this.genres,
  });

  factory ShelfBook.fromJson(Json json) => ShelfBook(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    library: switch (json['library']) {
      final v? => v as String,
      _ => throw const FormatException('library'),
    },
    author: switch (json['author']) {
      null => null,
      final v => v as String,
    },
    progressPercent: switch (json['progressPercent']) {
      null => null,
      final v => (v as num).toInt(),
    },
    series: switch (json['series']) {
      null => null,
      final v => v as String,
    },
    seriesId: switch (json['seriesId']) {
      null => null,
      final v => ProviderId.fromJson(v),
    },
    number: switch (json['number']) {
      null => null,
      final v => _number(v),
    },
    year: switch (json['year']) {
      null => null,
      final v => (v as num).toInt(),
    },
    status: switch (json['status']) {
      null => null,
      final v => ShelfBookStatus.fromJson(v),
    },
    words: switch (json['words']) {
      null => null,
      final v => (v as num).toInt(),
    },
    wordsLeft: switch (json['wordsLeft']) {
      null => null,
      final v => (v as num).toInt(),
    },
    rating: switch (json['rating']) {
      null => null,
      final v => ShelfBookRating.fromJson(v),
    },
    finishedAt: switch (json['finishedAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    authors: switch (json['authors']) {
      null => null,
      final v => [for (final e in v as List) BookAuthor.fromJson(e as Json)],
    },
    firstPublished: switch (json['firstPublished']) {
      null => null,
      final v => (v as num).toInt(),
    },
    recording: switch (json['recording']) {
      null => null,
      final v => BookRecording.fromJson(v as Json),
    },
    coverState: switch (json['coverState']) {
      null => null,
      final v => ShelfBookCoverState.fromJson(v),
    },
    startedIn: switch (json['startedIn']) {
      null => null,
      final v => v as String,
    },
    estimate: switch (json['estimate']) {
      null => null,
      final v => v as bool,
    },
    summary: switch (json['summary']) {
      null => null,
      final v => v as String,
    },
    genres: switch (json['genres']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final String id;
  final String title;
  final String library;
  final String? author;
  final int? progressPercent;
  final String? series;
  final ProviderId? seriesId;
  final double? number;
  final int? year;
  final ShelfBookStatus? status;
  final int? words;
  final int? wordsLeft;
  final ShelfBookRating? rating;
  final int? finishedAt;
  final List<BookAuthor>? authors;
  final int? firstPublished;
  final BookRecording? recording;
  final ShelfBookCoverState? coverState;
  final String? startedIn;
  final bool? estimate;
  final String? summary;
  final List<String>? genres;

  Json toJson() => {
    'id': id,
    'title': title,
    'library': library,
    if (author != null) 'author': author!,
    if (progressPercent != null) 'progressPercent': progressPercent!,
    if (series != null) 'series': series!,
    if (seriesId != null) 'seriesId': seriesId!.toJson(),
    if (number != null) 'number': number!,
    if (year != null) 'year': year!,
    if (status != null) 'status': status!.toJson(),
    if (words != null) 'words': words!,
    if (wordsLeft != null) 'wordsLeft': wordsLeft!,
    if (rating != null) 'rating': rating!.toJson(),
    if (finishedAt != null) 'finishedAt': finishedAt!,
    if (authors != null) 'authors': [for (final e in authors!) e.toJson()],
    if (firstPublished != null) 'firstPublished': firstPublished!,
    if (recording != null) 'recording': recording!.toJson(),
    if (coverState != null) 'coverState': coverState!.toJson(),
    if (startedIn != null) 'startedIn': startedIn!,
    if (estimate != null) 'estimate': estimate!,
    if (summary != null) 'summary': summary!,
    if (genres != null) 'genres': genres!,
  };
}

final class ShelfBooksChange {
  const ShelfBooksChange({this.add, this.remove});

  factory ShelfBooksChange.fromJson(Json json) => ShelfBooksChange(
    add: switch (json['add']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    remove: switch (json['remove']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final List<String>? add;
  final List<String>? remove;

  Json toJson() => {
    if (add != null) 'add': add!,
    if (remove != null) 'remove': remove!,
  };
}

final class ShelfCounts {
  const ShelfCounts({
    required this.all,
    required this.reading,
    required this.unread,
    required this.finished,
    this.listening,
  });

  factory ShelfCounts.fromJson(Json json) => ShelfCounts(
    all: switch (json['all']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('all'),
    },
    reading: switch (json['reading']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('reading'),
    },
    unread: switch (json['unread']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('unread'),
    },
    finished: switch (json['finished']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('finished'),
    },
    listening: switch (json['listening']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int all;
  final int reading;
  final int unread;
  final int finished;
  final int? listening;

  Json toJson() => {
    'all': all,
    'reading': reading,
    'unread': unread,
    'finished': finished,
    if (listening != null) 'listening': listening!,
  };
}

enum ShelfInputKind {
  collection('collection'),
  smart('smart');

  const ShelfInputKind(this.wire);
  final String wire;

  static ShelfInputKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ShelfInputKind: $value'),
  );

  String toJson() => wire;
}

enum ShelfInputSort {
  added('added'),
  title('title'),
  author('author'),
  manual('manual');

  const ShelfInputSort(this.wire);
  final String wire;

  static ShelfInputSort fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ShelfInputSort: $value'),
  );

  String toJson() => wire;
}

final class ShelfInput {
  const ShelfInput({
    this.kind,
    required this.name_,
    this.description,
    this.rules,
    this.sort,
    this.shared,
    this.home,
  });

  factory ShelfInput.fromJson(Json json) => ShelfInput(
    kind: switch (json['kind']) {
      null => null,
      final v => ShelfInputKind.fromJson(v),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    description: switch (json['description']) {
      null => null,
      final v => v as String,
    },
    rules: switch (json['rules']) {
      null => null,
      final v => ShelfRules.fromJson(v as Json),
    },
    sort: switch (json['sort']) {
      null => null,
      final v => ShelfInputSort.fromJson(v),
    },
    shared: switch (json['shared']) {
      null => null,
      final v => v as bool,
    },
    home: switch (json['home']) {
      null => null,
      final v => v as bool,
    },
  );

  final ShelfInputKind? kind;
  final String name_;
  final String? description;
  final ShelfRules? rules;
  final ShelfInputSort? sort;
  final bool? shared;
  final bool? home;

  Json toJson() => {
    if (kind != null) 'kind': kind!.toJson(),
    'name': name_,
    if (description != null) 'description': description!,
    if (rules != null) 'rules': rules!.toJson(),
    if (sort != null) 'sort': sort!.toJson(),
    if (shared != null) 'shared': shared!,
    if (home != null) 'home': home!,
  };
}

final class ShelfLibrary {
  const ShelfLibrary({required this.id, required this.name_});

  factory ShelfLibrary.fromJson(Json json) => ShelfLibrary(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
  );

  final String id;
  final String name_;

  Json toJson() => {'id': id, 'name': name_};
}

final class ShelfOrder {
  const ShelfOrder({required this.ids});

  factory ShelfOrder.fromJson(Json json) => ShelfOrder(
    ids: switch (json['ids']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('ids'),
    },
  );

  final List<String> ids;

  Json toJson() => {'ids': ids};
}

final class ShelfPreview {
  const ShelfPreview({required this.books, this.sample});

  factory ShelfPreview.fromJson(Json json) => ShelfPreview(
    books: switch (json['books']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('books'),
    },
    sample: switch (json['sample']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final int books;
  final List<String>? sample;

  Json toJson() => {'books': books, if (sample != null) 'sample': sample!};
}

enum ShelfRulesFormatsItem {
  epub('epub'),
  pdf('pdf'),
  comic('comic');

  const ShelfRulesFormatsItem(this.wire);
  final String wire;

  static ShelfRulesFormatsItem fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown ShelfRulesFormatsItem: $value'),
  );

  String toJson() => wire;
}

enum ShelfRulesStatesItem {
  unread('unread'),
  reading('reading'),
  finished('finished');

  const ShelfRulesStatesItem(this.wire);
  final String wire;

  static ShelfRulesStatesItem fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ShelfRulesStatesItem: $value'),
  );

  String toJson() => wire;
}

enum ShelfRulesRatingsItem {
  loved('loved'),
  liked('liked'),
  not('not'),
  unrated('unrated');

  const ShelfRulesRatingsItem(this.wire);
  final String wire;

  static ShelfRulesRatingsItem fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown ShelfRulesRatingsItem: $value'),
  );

  String toJson() => wire;
}

final class ShelfRules {
  const ShelfRules({
    this.authors,
    this.series,
    this.genres,
    this.formats,
    this.states,
    this.ratings,
    this.addedWithinDays,
    this.minHours,
    this.maxHours,
    this.libraries,
  });

  factory ShelfRules.fromJson(Json json) => ShelfRules(
    authors: switch (json['authors']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    series: switch (json['series']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    genres: switch (json['genres']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    formats: switch (json['formats']) {
      null => null,
      final v => [for (final e in v as List) ShelfRulesFormatsItem.fromJson(e)],
    },
    states: switch (json['states']) {
      null => null,
      final v => [for (final e in v as List) ShelfRulesStatesItem.fromJson(e)],
    },
    ratings: switch (json['ratings']) {
      null => null,
      final v => [for (final e in v as List) ShelfRulesRatingsItem.fromJson(e)],
    },
    addedWithinDays: switch (json['addedWithinDays']) {
      null => null,
      final v => (v as num).toInt(),
    },
    minHours: switch (json['minHours']) {
      null => null,
      final v => _number(v),
    },
    maxHours: switch (json['maxHours']) {
      null => null,
      final v => _number(v),
    },
    libraries: switch (json['libraries']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final List<String>? authors;
  final List<String>? series;
  final List<String>? genres;
  final List<ShelfRulesFormatsItem>? formats;
  final List<ShelfRulesStatesItem>? states;
  final List<ShelfRulesRatingsItem>? ratings;
  final int? addedWithinDays;
  final double? minHours;
  final double? maxHours;
  final List<String>? libraries;

  Json toJson() => {
    if (authors != null) 'authors': authors!,
    if (series != null) 'series': series!,
    if (genres != null) 'genres': genres!,
    if (formats != null) 'formats': [for (final e in formats!) e.toJson()],
    if (states != null) 'states': [for (final e in states!) e.toJson()],
    if (ratings != null) 'ratings': [for (final e in ratings!) e.toJson()],
    if (addedWithinDays != null) 'addedWithinDays': addedWithinDays!,
    if (minHours != null) 'minHours': minHours!,
    if (maxHours != null) 'maxHours': maxHours!,
    if (libraries != null) 'libraries': libraries!,
  };
}

final class Showcase {
  const Showcase({required this.covers, this.name_ = 'Home Library'});

  factory Showcase.fromJson(Json json) => Showcase(
    covers: switch (json['covers']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('covers'),
    },
    name_: switch (json['name']) {
      null => 'Home Library',
      final v => v as String,
    },
  );

  final List<String> covers;
  final String name_;

  Json toJson() => {'covers': covers, 'name': name_};
}

final class SignInMethods {
  const SignInMethods({this.wordPerch, this.kavita, this.oidc});

  factory SignInMethods.fromJson(Json json) => SignInMethods(
    wordPerch: switch (json['wordPerch']) {
      null => null,
      final v => v as bool,
    },
    kavita: switch (json['kavita']) {
      null => null,
      final v => v as bool,
    },
    oidc: switch (json['oidc']) {
      null => null,
      final v => OidcMethod.fromJson(v as Json),
    },
  );

  final bool? wordPerch;
  final bool? kavita;
  final OidcMethod? oidc;

  Json toJson() => {
    if (wordPerch != null) 'wordPerch': wordPerch!,
    if (kavita != null) 'kavita': kavita!,
    if (oidc != null) 'oidc': oidc!.toJson(),
  };
}

final class SignOutOthers {
  const SignOutOthers({this.password});

  factory SignOutOthers.fromJson(Json json) => SignOutOthers(
    password: switch (json['password']) {
      null => null,
      final v => v as String,
    },
  );

  final String? password;

  Json toJson() => {if (password != null) 'password': password!};
}

final class SignedInDevice {
  const SignedInDevice({
    required this.id,
    this.name_,
    required this.kind,
    this.signedInAt,
    this.lastActiveAt,
    required this.current,
    this.reading,
  });

  factory SignedInDevice.fromJson(Json json) => SignedInDevice(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      null => null,
      final v => v as String,
    },
    kind: switch (json['kind']) {
      final v? => SignedInDeviceKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    signedInAt: switch (json['signedInAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    lastActiveAt: switch (json['lastActiveAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    current: switch (json['current']) {
      final v? => v as bool,
      _ => throw const FormatException('current'),
    },
    reading: switch (json['reading']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String? name_;
  final SignedInDeviceKind kind;
  final int? signedInAt;
  final int? lastActiveAt;
  final bool current;
  final String? reading;

  Json toJson() => {
    'id': id,
    if (name_ != null) 'name': name_!,
    'kind': kind.toJson(),
    if (signedInAt != null) 'signedInAt': signedInAt!,
    if (lastActiveAt != null) 'lastActiveAt': lastActiveAt!,
    'current': current,
    if (reading != null) 'reading': reading!,
  };
}

enum SignedInDeviceKind {
  unknown('unknown'),
  phone('phone'),
  tablet('tablet'),
  browser('browser'),
  tv('tv');

  const SignedInDeviceKind(this.wire);
  final String wire;

  static SignedInDeviceKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown SignedInDeviceKind: $value'),
  );

  String toJson() => wire;
}

final class SignedInDevices {
  const SignedInDevices({
    required this.devices,
    required this.passwordToSignOutOthers,
  });

  factory SignedInDevices.fromJson(Json json) => SignedInDevices(
    devices: switch (json['devices']) {
      final v? => [
        for (final e in v as List) SignedInDevice.fromJson(e as Json),
      ],
      _ => throw const FormatException('devices'),
    },
    passwordToSignOutOthers: switch (json['passwordToSignOutOthers']) {
      final v? => v as bool,
      _ => throw const FormatException('passwordToSignOutOthers'),
    },
  );

  final List<SignedInDevice> devices;
  final bool passwordToSignOutOthers;

  Json toJson() => {
    'devices': [for (final e in devices) e.toJson()],
    'passwordToSignOutOthers': passwordToSignOutOthers,
  };
}

final class SourceReplacementInput {
  const SourceReplacementInput({required this.reviewId, required this.authKey});

  factory SourceReplacementInput.fromJson(Json json) => SourceReplacementInput(
    reviewId: switch (json['reviewId']) {
      final v? => v as String,
      _ => throw const FormatException('reviewId'),
    },
    authKey: switch (json['authKey']) {
      final v? => v as String,
      _ => throw const FormatException('authKey'),
    },
  );

  final String reviewId;
  final String authKey;

  Json toJson() => {'reviewId': reviewId, 'authKey': authKey};
}

final class SourceReplacementPreviewArchived {
  const SourceReplacementPreviewArchived({
    required this.readers,
    required this.titles,
    required this.checkpoints,
  });

  factory SourceReplacementPreviewArchived.fromJson(Json json) =>
      SourceReplacementPreviewArchived(
        readers: switch (json['readers']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('readers'),
        },
        titles: switch (json['titles']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('titles'),
        },
        checkpoints: switch (json['checkpoints']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('checkpoints'),
        },
      );

  final int readers;
  final int titles;
  final int checkpoints;

  Json toJson() => {
    'readers': readers,
    'titles': titles,
    'checkpoints': checkpoints,
  };
}

final class SourceReplacementPreview {
  const SourceReplacementPreview({
    required this.reviewId,
    required this.currentGeneration,
    required this.nextGeneration,
    required this.origin,
    required this.version,
    required this.availableLibraries,
    required this.archived,
    required this.expiresAt,
    required this.matchesCurrentInstallation,
  });

  factory SourceReplacementPreview.fromJson(Json json) =>
      SourceReplacementPreview(
        reviewId: switch (json['reviewId']) {
          final v? => v as String,
          _ => throw const FormatException('reviewId'),
        },
        currentGeneration: switch (json['currentGeneration']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('currentGeneration'),
        },
        nextGeneration: switch (json['nextGeneration']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('nextGeneration'),
        },
        origin: switch (json['origin']) {
          final v? => v as String,
          _ => throw const FormatException('origin'),
        },
        version: switch (json['version']) {
          final v? => v as String,
          _ => throw const FormatException('version'),
        },
        availableLibraries: switch (json['availableLibraries']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('availableLibraries'),
        },
        archived: switch (json['archived']) {
          final v? => SourceReplacementPreviewArchived.fromJson(v as Json),
          _ => throw const FormatException('archived'),
        },
        expiresAt: switch (json['expiresAt']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('expiresAt'),
        },
        matchesCurrentInstallation:
            switch (json['matchesCurrentInstallation']) {
              final v? => v as bool,
              _ => throw const FormatException('matchesCurrentInstallation'),
            },
      );

  final String reviewId;
  final int currentGeneration;
  final int nextGeneration;
  final String origin;
  final String version;
  final int availableLibraries;
  final SourceReplacementPreviewArchived archived;
  final int expiresAt;
  final bool matchesCurrentInstallation;

  Json toJson() => {
    'reviewId': reviewId,
    'currentGeneration': currentGeneration,
    'nextGeneration': nextGeneration,
    'origin': origin,
    'version': version,
    'availableLibraries': availableLibraries,
    'archived': archived.toJson(),
    'expiresAt': expiresAt,
    'matchesCurrentInstallation': matchesCurrentInstallation,
  };
}

final class SourceReplacementResult {
  const SourceReplacementResult({required this.generation});

  factory SourceReplacementResult.fromJson(Json json) =>
      SourceReplacementResult(
        generation: switch (json['generation']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('generation'),
        },
      );

  final int generation;

  Json toJson() => {'generation': generation};
}

final class SpeechConsent {
  const SpeechConsent({required this.allowed, required this.destination});

  factory SpeechConsent.fromJson(Json json) => SpeechConsent(
    allowed: switch (json['allowed']) {
      final v? => v as bool,
      _ => throw const FormatException('allowed'),
    },
    destination: switch (json['destination']) {
      final v? => v as String,
      _ => throw const FormatException('destination'),
    },
  );

  final bool allowed;
  final String destination;

  Json toJson() => {'allowed': allowed, 'destination': destination};
}

final class SpeechPassage {
  const SpeechPassage({
    required this.edition,
    required this.href,
    required this.start,
    required this.end,
    required this.voice,
    required this.speedPercent,
  });

  factory SpeechPassage.fromJson(Json json) => SpeechPassage(
    edition: switch (json['edition']) {
      final v? => v as String,
      _ => throw const FormatException('edition'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    voice: switch (json['voice']) {
      final v? => v as String,
      _ => throw const FormatException('voice'),
    },
    speedPercent: switch (json['speedPercent']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('speedPercent'),
    },
  );

  final String edition;
  final String href;
  final int start;
  final int end;
  final String voice;
  final int speedPercent;

  Json toJson() => {
    'edition': edition,
    'href': href,
    'start': start,
    'end': end,
    'voice': voice,
    'speedPercent': speedPercent,
  };
}

final class SpeechService {
  const SpeechService({
    required this.address,
    required this.hasKey,
    required this.hasCertificate,
    required this.model,
    required this.voices,
  });

  factory SpeechService.fromJson(Json json) => SpeechService(
    address: switch (json['address']) {
      final v? => v as String,
      _ => throw const FormatException('address'),
    },
    hasKey: switch (json['hasKey']) {
      final v? => v as bool,
      _ => throw const FormatException('hasKey'),
    },
    hasCertificate: switch (json['hasCertificate']) {
      final v? => v as bool,
      _ => throw const FormatException('hasCertificate'),
    },
    model: switch (json['model']) {
      final v? => v as String,
      _ => throw const FormatException('model'),
    },
    voices: switch (json['voices']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('voices'),
    },
  );

  final String address;
  final bool hasKey;
  final bool hasCertificate;
  final String model;
  final List<String> voices;

  Json toJson() => {
    'address': address,
    'hasKey': hasKey,
    'hasCertificate': hasCertificate,
    'model': model,
    'voices': voices,
  };
}

final class SpeechServiceChange {
  const SpeechServiceChange({
    required this.address,
    this.key,
    this.certificate,
    this.model,
    this.voices,
  });

  factory SpeechServiceChange.fromJson(Json json) => SpeechServiceChange(
    address: switch (json['address']) {
      final v? => v as String,
      _ => throw const FormatException('address'),
    },
    key: switch (json['key']) {
      null => null,
      final v => v as String,
    },
    certificate: switch (json['certificate']) {
      null => null,
      final v => v as String,
    },
    model: switch (json['model']) {
      null => null,
      final v => v as String,
    },
    voices: switch (json['voices']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final String address;
  final String? key;
  final String? certificate;
  final String? model;
  final List<String>? voices;

  Json toJson() => {
    'address': address,
    if (key != null) 'key': key!,
    if (certificate != null) 'certificate': certificate!,
    if (model != null) 'model': model!,
    if (voices != null) 'voices': voices!,
  };
}

final class SpeechSpeaker {
  const SpeechSpeaker({
    required this.id,
    required this.name_,
    required this.destination,
    this.kept,
    required this.paidBy,
    required this.allowed,
    this.notOnThisTv,
    this.wordTimes,
  });

  factory SpeechSpeaker.fromJson(Json json) => SpeechSpeaker(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    destination: switch (json['destination']) {
      final v? => v as String,
      _ => throw const FormatException('destination'),
    },
    kept: switch (json['kept']) {
      null => null,
      final v => v as String,
    },
    paidBy: switch (json['paidBy']) {
      final v? => PluginPayer.fromJson(v),
      _ => throw const FormatException('paidBy'),
    },
    allowed: switch (json['allowed']) {
      final v? => v as bool,
      _ => throw const FormatException('allowed'),
    },
    notOnThisTv: switch (json['notOnThisTv']) {
      null => null,
      final v => v as bool,
    },
    wordTimes: switch (json['wordTimes']) {
      null => null,
      final v => v as bool,
    },
  );

  final String id;
  final String name_;
  final String destination;
  final String? kept;
  final PluginPayer paidBy;
  final bool allowed;
  final bool? notOnThisTv;
  final bool? wordTimes;

  Json toJson() => {
    'id': id,
    'name': name_,
    'destination': destination,
    if (kept != null) 'kept': kept!,
    'paidBy': paidBy.toJson(),
    'allowed': allowed,
    if (notOnThisTv != null) 'notOnThisTv': notOnThisTv!,
    if (wordTimes != null) 'wordTimes': wordTimes!,
  };
}

final class SpeechSpeakers {
  const SpeechSpeakers({required this.speakers});

  factory SpeechSpeakers.fromJson(Json json) => SpeechSpeakers(
    speakers: switch (json['speakers']) {
      final v? => [
        for (final e in v as List) SpeechSpeaker.fromJson(e as Json),
      ],
      _ => throw const FormatException('speakers'),
    },
  );

  final List<SpeechSpeaker> speakers;

  Json toJson() => {
    'speakers': [for (final e in speakers) e.toJson()],
  };
}

final class SpeechTimedStart {
  const SpeechTimedStart({required this.audio, required this.wordTimes});

  factory SpeechTimedStart.fromJson(Json json) => SpeechTimedStart(
    audio: switch (json['audio']) {
      final v? => v as String,
      _ => throw const FormatException('audio'),
    },
    wordTimes: switch (json['wordTimes']) {
      final v? => v as bool,
      _ => throw const FormatException('wordTimes'),
    },
  );

  final String audio;
  final bool wordTimes;

  Json toJson() => {'audio': audio, 'wordTimes': wordTimes};
}

final class SpeechTimedWords {
  const SpeechTimedWords({required this.words});

  factory SpeechTimedWords.fromJson(Json json) => SpeechTimedWords(
    words: switch (json['words']) {
      final v? => [for (final e in v as List) SpeechWord.fromJson(e as Json)],
      _ => throw const FormatException('words'),
    },
  );

  final List<SpeechWord> words;

  Json toJson() => {
    'words': [for (final e in words) e.toJson()],
  };
}

final class SpeechVoice {
  const SpeechVoice({
    required this.id,
    required this.name_,
    this.language,
    this.description,
  });

  factory SpeechVoice.fromJson(Json json) => SpeechVoice(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    language: switch (json['language']) {
      null => null,
      final v => v as String,
    },
    description: switch (json['description']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String name_;
  final String? language;
  final String? description;

  Json toJson() => {
    'id': id,
    'name': name_,
    if (language != null) 'language': language!,
    if (description != null) 'description': description!,
  };
}

final class SpeechVoices {
  const SpeechVoices({required this.voices});

  factory SpeechVoices.fromJson(Json json) => SpeechVoices(
    voices: switch (json['voices']) {
      final v? => [for (final e in v as List) SpeechVoice.fromJson(e as Json)],
      _ => throw const FormatException('voices'),
    },
  );

  final List<SpeechVoice> voices;

  Json toJson() => {
    'voices': [for (final e in voices) e.toJson()],
  };
}

final class SpeechWord {
  const SpeechWord({
    required this.start,
    required this.end,
    required this.fromMs,
    required this.toMs,
  });

  factory SpeechWord.fromJson(Json json) => SpeechWord(
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    fromMs: switch (json['fromMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('fromMs'),
    },
    toMs: switch (json['toMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('toMs'),
    },
  );

  final int start;
  final int end;
  final int fromMs;
  final int toMs;

  Json toJson() => {'start': start, 'end': end, 'fromMs': fromMs, 'toMs': toMs};
}

final class SpendBounds {
  const SpendBounds({required this.perTask, required this.daily});

  factory SpendBounds.fromJson(Json json) => SpendBounds(
    perTask: switch (json['perTask']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('perTask'),
    },
    daily: switch (json['daily']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('daily'),
    },
  );

  final int perTask;
  final int daily;

  Json toJson() => {'perTask': perTask, 'daily': daily};
}

final class SpendConsent {
  const SpendConsent({
    required this.provider,
    required this.perTask,
    required this.daily,
    this.currency,
    required this.acceptedAt,
    required this.revision,
  });

  factory SpendConsent.fromJson(Json json) => SpendConsent(
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    perTask: switch (json['perTask']) {
      null => null,
      final v => (v as num).toInt(),
    },
    daily: switch (json['daily']) {
      null => null,
      final v => (v as num).toInt(),
    },
    currency: switch (json['currency']) {
      null => null,
      final v => v as String,
    },
    acceptedAt: switch (json['acceptedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('acceptedAt'),
    },
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
  );

  final String provider;
  final int? perTask;
  final int? daily;
  final String? currency;
  final int acceptedAt;
  final int revision;

  Json toJson() => {
    'provider': provider,
    'perTask': perTask == null ? null : perTask!,
    'daily': daily == null ? null : daily!,
    if (currency != null) 'currency': currency!,
    'acceptedAt': acceptedAt,
    'revision': revision,
  };
}

final class StaleAudiobookPlace {
  const StaleAudiobookPlace({required this.code, this.current});

  factory StaleAudiobookPlace.fromJson(Json json) => StaleAudiobookPlace(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    current: switch (json['current']) {
      null => null,
      final v => AudiobookPlace.fromJson(v as Json),
    },
  );

  final String code;
  final AudiobookPlace? current;

  Json toJson() => {
    'code': code,
    if (current != null) 'current': current!.toJson(),
  };
}

final class StaleCheckpoint {
  const StaleCheckpoint({required this.code, required this.current});

  factory StaleCheckpoint.fromJson(Json json) => StaleCheckpoint(
    code: switch (json['code']) {
      final v? => v as String,
      _ => throw const FormatException('code'),
    },
    current: switch (json['current']) {
      null => null,
      final v => Checkpoint.fromJson(v as Json),
    },
  );

  final String code;
  final Checkpoint? current;

  Json toJson() => {
    'code': code,
    'current': current == null ? null : current!.toJson(),
  };
}

final class StatsPeriod {
  const StatsPeriod({
    this.minutes,
    this.words,
    this.booksFinished,
    this.activeDays,
  });

  factory StatsPeriod.fromJson(Json json) => StatsPeriod(
    minutes: switch (json['minutes']) {
      null => null,
      final v => (v as num).toInt(),
    },
    words: switch (json['words']) {
      null => null,
      final v => (v as num).toInt(),
    },
    booksFinished: switch (json['booksFinished']) {
      null => null,
      final v => (v as num).toInt(),
    },
    activeDays: switch (json['activeDays']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int? minutes;
  final int? words;
  final int? booksFinished;
  final int? activeDays;

  Json toJson() => {
    if (minutes != null) 'minutes': minutes!,
    if (words != null) 'words': words!,
    if (booksFinished != null) 'booksFinished': booksFinished!,
    if (activeDays != null) 'activeDays': activeDays!,
  };
}

final class StudyBlock {
  const StudyBlock({
    required this.kind,
    required this.sources,
    this.text,
    this.ai,
  });

  factory StudyBlock.fromJson(Json json) => StudyBlock(
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    sources: switch (json['sources']) {
      final v? => [for (final e in v as List) (e as num).toInt()],
      _ => throw const FormatException('sources'),
    },
    text: switch (json['text']) {
      null => null,
      final v => v as String,
    },
    ai: switch (json['ai']) {
      null => null,
      final v => v as bool,
    },
  );

  final String kind;
  final List<int> sources;
  final String? text;
  final bool? ai;

  Json toJson() => {
    'kind': kind,
    'sources': sources,
    if (text != null) 'text': text!,
    if (ai != null) 'ai': ai!,
  };
}

final class StudyCost {
  const StudyCost({
    this.currency,
    this.estimate,
    this.ceiling,
    this.free = false,
  });

  factory StudyCost.fromJson(Json json) => StudyCost(
    currency: switch (json['currency']) {
      null => null,
      final v => v as String,
    },
    estimate: switch (json['estimate']) {
      null => null,
      final v => (v as num).toInt(),
    },
    ceiling: switch (json['ceiling']) {
      null => null,
      final v => (v as num).toInt(),
    },
    free: switch (json['free']) {
      null => false,
      final v => v as bool,
    },
  );

  final String? currency;
  final int? estimate;
  final int? ceiling;
  final bool free;

  Json toJson() => {
    if (currency != null) 'currency': currency!,
    if (estimate != null) 'estimate': estimate!,
    if (ceiling != null) 'ceiling': ceiling!,
    'free': free,
  };
}

final class StudyJobStatus {
  const StudyJobStatus({
    required this.id,
    required this.state,
    this.result,
    this.reason,
    this.runAt,
  });

  factory StudyJobStatus.fromJson(Json json) => StudyJobStatus(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    state: switch (json['state']) {
      final v? => v as Object,
      _ => throw const FormatException('state'),
    },
    result: switch (json['result']) {
      null => null,
      final v => StudyPrompt.fromJson(v as Json),
    },
    reason: switch (json['reason']) {
      null => null,
      final v => v as String,
    },
    runAt: switch (json['runAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String id;
  final Object state;
  final StudyPrompt? result;
  final String? reason;
  final int? runAt;

  Json toJson() => {
    'id': id,
    'state': state,
    if (result != null) 'result': result!.toJson(),
    if (reason != null) 'reason': reason!,
    if (runAt != null) 'runAt': runAt!,
  };
}

final class StudyNote {
  const StudyNote({
    required this.question,
    required this.quote,
    required this.href,
    required this.start,
    required this.end,
    required this.id,
    required this.createdAt,
    this.revision,
    this.reflection,
  });

  factory StudyNote.fromJson(Json json) => StudyNote(
    question: switch (json['question']) {
      final v? => v as String,
      _ => throw const FormatException('question'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    revision: switch (json['revision']) {
      null => null,
      final v => (v as num).toInt(),
    },
    reflection: switch (json['reflection']) {
      null => null,
      final v => v as String,
    },
  );

  final String question;
  final String quote;
  final String href;
  final int start;
  final int end;
  final String id;
  final int createdAt;
  final int? revision;
  final String? reflection;

  Json toJson() => {
    'question': question,
    'quote': quote,
    'href': href,
    'start': start,
    'end': end,
    'id': id,
    'createdAt': createdAt,
    if (revision != null) 'revision': revision!,
    if (reflection != null) 'reflection': reflection!,
  };
}

final class StudyNoteChange {
  const StudyNoteChange({
    required this.revision,
    required this.operationId,
    this.reflection,
    this.restoreRevision,
  });

  factory StudyNoteChange.fromJson(Json json) => StudyNoteChange(
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    reflection: switch (json['reflection']) {
      null => null,
      final v => v as String,
    },
    restoreRevision: switch (json['restoreRevision']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int revision;
  final String operationId;
  final String? reflection;
  final int? restoreRevision;

  Json toJson() => {
    'revision': revision,
    'operationId': operationId,
    if (reflection != null) 'reflection': reflection!,
    if (restoreRevision != null) 'restoreRevision': restoreRevision!,
  };
}

final class StudyNoteInput {
  const StudyNoteInput({required this.jobId});

  factory StudyNoteInput.fromJson(Json json) => StudyNoteInput(
    jobId: switch (json['jobId']) {
      final v? => v as String,
      _ => throw const FormatException('jobId'),
    },
  );

  final String jobId;

  Json toJson() => {'jobId': jobId};
}

final class StudyNoteRevision {
  const StudyNoteRevision({
    required this.revision,
    required this.reflection,
    required this.createdAt,
    this.restoredFrom,
  });

  factory StudyNoteRevision.fromJson(Json json) => StudyNoteRevision(
    revision: switch (json['revision']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('revision'),
    },
    reflection: switch (json['reflection']) {
      final v? => v as String,
      _ => throw const FormatException('reflection'),
    },
    createdAt: switch (json['createdAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('createdAt'),
    },
    restoredFrom: switch (json['restoredFrom']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int revision;
  final String reflection;
  final int createdAt;
  final int? restoredFrom;

  Json toJson() => {
    'revision': revision,
    'reflection': reflection,
    'createdAt': createdAt,
    if (restoredFrom != null) 'restoredFrom': restoredFrom!,
  };
}

final class StudyOperation {
  const StudyOperation({required this.operation, required this.status});

  factory StudyOperation.fromJson(Json json) => StudyOperation(
    operation: switch (json['operation']) {
      final v? => v as String,
      _ => throw const FormatException('operation'),
    },
    status: switch (json['status']) {
      final v? => v as String,
      _ => throw const FormatException('status'),
    },
  );

  final String operation;
  final String status;

  Json toJson() => {'operation': operation, 'status': status};
}

final class StudyPage {
  const StudyPage({
    required this.mode,
    this.upTo,
    this.chapter,
    this.sources,
    this.blocks,
    this.questions,
    this.session,
    this.results,
    this.record,
    this.preparing,
    this.cached,
    this.message,
    this.requested,
    this.from,
    this.person,
    this.withheld = 0,
  });

  factory StudyPage.fromJson(Json json) => StudyPage(
    mode: switch (json['mode']) {
      final v? => v as String,
      _ => throw const FormatException('mode'),
    },
    upTo: switch (json['upTo']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    sources: switch (json['sources']) {
      null => null,
      final v => [for (final e in v as List) StudySource.fromJson(e as Json)],
    },
    blocks: switch (json['blocks']) {
      null => null,
      final v => [for (final e in v as List) StudyBlock.fromJson(e as Json)],
    },
    questions: switch (json['questions']) {
      null => null,
      final v => [for (final e in v as List) Challenge.fromJson(e as Json)],
    },
    session: switch (json['session']) {
      null => null,
      final v => v as String,
    },
    results: switch (json['results']) {
      null => null,
      final v => [for (final e in v as List) e as bool],
    },
    record: switch (json['record']) {
      null => null,
      final v => StudyRecord.fromJson(v as Json),
    },
    preparing: switch (json['preparing']) {
      null => null,
      final v => v as bool,
    },
    cached: switch (json['cached']) {
      null => null,
      final v => v as bool,
    },
    message: switch (json['message']) {
      null => null,
      final v => v as String,
    },
    requested: switch (json['requested']) {
      null => null,
      final v => (v as num).toInt(),
    },
    from: switch (json['from']) {
      null => null,
      final v => (v as num).toInt(),
    },
    person: switch (json['person']) {
      null => null,
      final v => v as String,
    },
    withheld: switch (json['withheld']) {
      null => 0,
      final v => (v as num).toInt(),
    },
  );

  final String mode;
  final int? upTo;
  final int? chapter;
  final List<StudySource>? sources;
  final List<StudyBlock>? blocks;
  final List<Challenge>? questions;
  final String? session;
  final List<bool>? results;
  final StudyRecord? record;
  final bool? preparing;
  final bool? cached;
  final String? message;
  final int? requested;
  final int? from;
  final String? person;
  final int withheld;

  Json toJson() => {
    'mode': mode,
    if (upTo != null) 'upTo': upTo!,
    if (chapter != null) 'chapter': chapter!,
    if (sources != null) 'sources': [for (final e in sources!) e.toJson()],
    if (blocks != null) 'blocks': [for (final e in blocks!) e.toJson()],
    if (questions != null)
      'questions': [for (final e in questions!) e.toJson()],
    if (session != null) 'session': session!,
    if (results != null) 'results': results!,
    if (record != null) 'record': record!.toJson(),
    if (preparing != null) 'preparing': preparing!,
    if (cached != null) 'cached': cached!,
    if (message != null) 'message': message!,
    if (requested != null) 'requested': requested!,
    if (from != null) 'from': from!,
    if (person != null) 'person': person!,
    'withheld': withheld,
  };
}

final class StudyPrompt {
  const StudyPrompt({
    required this.question,
    required this.quote,
    required this.href,
    required this.start,
    required this.end,
  });

  factory StudyPrompt.fromJson(Json json) => StudyPrompt(
    question: switch (json['question']) {
      final v? => v as String,
      _ => throw const FormatException('question'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
  );

  final String question;
  final String quote;
  final String href;
  final int start;
  final int end;

  Json toJson() => {
    'question': question,
    'quote': quote,
    'href': href,
    'start': start,
    'end': end,
  };
}

final class StudyRecord {
  const StudyRecord({
    this.complete,
    this.correct,
    this.attempts,
    this.weak,
    this.recent,
    this.pending,
    this.total,
  });

  factory StudyRecord.fromJson(Json json) => StudyRecord(
    complete: switch (json['complete']) {
      null => null,
      final v => (v as num).toInt(),
    },
    correct: switch (json['correct']) {
      null => null,
      final v => (v as num).toInt(),
    },
    attempts: switch (json['attempts']) {
      null => null,
      final v => (v as num).toInt(),
    },
    weak: switch (json['weak']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    recent: switch (json['recent']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    pending: switch (json['pending']) {
      null => null,
      final v => (v as num).toInt(),
    },
    total: switch (json['total']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int? complete;
  final int? correct;
  final int? attempts;
  final List<String>? weak;
  final List<String>? recent;
  final int? pending;
  final int? total;

  Json toJson() => {
    if (complete != null) 'complete': complete!,
    if (correct != null) 'correct': correct!,
    if (attempts != null) 'attempts': attempts!,
    if (weak != null) 'weak': weak!,
    if (recent != null) 'recent': recent!,
    if (pending != null) 'pending': pending!,
    if (total != null) 'total': total!,
  };
}

final class StudyRequest {
  const StudyRequest({
    this.choice,
    this.operationId,
    this.mode,
    this.chapter,
    this.depth,
    this.count,
    this.noteId,
    this.lens,
    this.session,
    this.index_,
    this.picks,
    this.restart,
    this.resumeOnly = false,
    this.compareTo,
    this.from,
    this.person,
  });

  factory StudyRequest.fromJson(Json json) => StudyRequest(
    choice: switch (json['choice']) {
      null => null,
      final v => v as String,
    },
    operationId: switch (json['operationId']) {
      null => null,
      final v => v as String,
    },
    mode: switch (json['mode']) {
      null => null,
      final v => v as Object,
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    depth: switch (json['depth']) {
      null => null,
      final v => v as Object,
    },
    count: switch (json['count']) {
      null => null,
      final v => (v as num).toInt(),
    },
    noteId: switch (json['noteId']) {
      null => null,
      final v => v as String,
    },
    lens: switch (json['lens']) {
      null => null,
      final v => v as Object,
    },
    session: switch (json['session']) {
      null => null,
      final v => v as String,
    },
    index_: switch (json['index']) {
      null => null,
      final v => (v as num).toInt(),
    },
    picks: switch (json['picks']) {
      null => null,
      final v => [for (final e in v as List) (e as num).toInt()],
    },
    restart: switch (json['restart']) {
      null => null,
      final v => v as bool,
    },
    resumeOnly: switch (json['resumeOnly']) {
      null => false,
      final v => v as bool,
    },
    compareTo: switch (json['compareTo']) {
      null => null,
      final v => v as String,
    },
    from: switch (json['from']) {
      null => null,
      final v => (v as num).toInt(),
    },
    person: switch (json['person']) {
      null => null,
      final v => v as String,
    },
  );

  final String? choice;
  final String? operationId;
  final Object? mode;
  final int? chapter;
  final Object? depth;
  final int? count;
  final String? noteId;
  final Object? lens;
  final String? session;
  final int? index_;
  final List<int>? picks;
  final bool? restart;
  final bool resumeOnly;
  final String? compareTo;
  final int? from;
  final String? person;

  Json toJson() => {
    if (choice != null) 'choice': choice!,
    if (operationId != null) 'operationId': operationId!,
    if (mode != null) 'mode': mode!,
    if (chapter != null) 'chapter': chapter!,
    if (depth != null) 'depth': depth!,
    if (count != null) 'count': count!,
    if (noteId != null) 'noteId': noteId!,
    if (lens != null) 'lens': lens!,
    if (session != null) 'session': session!,
    if (index_ != null) 'index': index_!,
    if (picks != null) 'picks': picks!,
    if (restart != null) 'restart': restart!,
    'resumeOnly': resumeOnly,
    if (compareTo != null) 'compareTo': compareTo!,
    if (from != null) 'from': from!,
    if (person != null) 'person': person!,
  };
}

final class StudyRun {
  const StudyRun({
    required this.operationId,
    required this.preparationId,
    this.confirmation,
  });

  factory StudyRun.fromJson(Json json) => StudyRun(
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    preparationId: switch (json['preparationId']) {
      final v? => v as String,
      _ => throw const FormatException('preparationId'),
    },
    confirmation: switch (json['confirmation']) {
      null => null,
      final v => v as String,
    },
  );

  final String operationId;
  final String preparationId;
  final String? confirmation;

  Json toJson() => {
    'operationId': operationId,
    'preparationId': preparationId,
    if (confirmation != null) 'confirmation': confirmation!,
  };
}

enum StudySaveFormat {
  note('note'),
  card('card');

  const StudySaveFormat(this.wire);
  final String wire;

  static StudySaveFormat fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown StudySaveFormat: $value'),
  );

  String toJson() => wire;
}

final class StudySave {
  const StudySave({
    required this.operationId,
    required this.block,
    required this.format,
  });

  factory StudySave.fromJson(Json json) => StudySave(
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    block: switch (json['block']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('block'),
    },
    format: switch (json['format']) {
      final v? => StudySaveFormat.fromJson(v),
      _ => throw const FormatException('format'),
    },
  );

  final String operationId;
  final int block;
  final StudySaveFormat format;

  Json toJson() => {
    'operationId': operationId,
    'block': block,
    'format': format.toJson(),
  };
}

final class StudySource {
  const StudySource({
    required this.chapter,
    required this.href,
    required this.start,
    required this.end,
    required this.quote,
    this.names,
    this.highlighted,
  });

  factory StudySource.fromJson(Json json) => StudySource(
    chapter: switch (json['chapter']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('chapter'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    names: switch (json['names']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    highlighted: switch (json['highlighted']) {
      null => null,
      final v => v as bool,
    },
  );

  final int chapter;
  final String href;
  final int start;
  final int end;
  final String quote;
  final List<String>? names;
  final bool? highlighted;

  Json toJson() => {
    'chapter': chapter,
    'href': href,
    'start': start,
    'end': end,
    'quote': quote,
    if (names != null) 'names': names!,
    if (highlighted != null) 'highlighted': highlighted!,
  };
}

final class Suggestion {
  const Suggestion({
    required this.plugin,
    required this.source,
    required this.fields,
  });

  factory Suggestion.fromJson(Json json) => Suggestion(
    plugin: switch (json['plugin']) {
      final v? => v as String,
      _ => throw const FormatException('plugin'),
    },
    source: switch (json['source']) {
      final v? => v as String,
      _ => throw const FormatException('source'),
    },
    fields: switch (json['fields']) {
      final v? => SuggestionFields.fromJson(v as Json),
      _ => throw const FormatException('fields'),
    },
  );

  final String plugin;
  final String source;
  final SuggestionFields fields;

  Json toJson() => {
    'plugin': plugin,
    'source': source,
    'fields': fields.toJson(),
  };
}

final class SuggestionFields {
  const SuggestionFields({
    required this.reference,
    required this.title,
    required this.authors,
    required this.description,
    required this.firstPublishedYear,
    required this.subjects,
    required this.isbn13,
    required this.pageCount,
    required this.link,
  });

  factory SuggestionFields.fromJson(Json json) => SuggestionFields(
    reference: switch (json['reference']) {
      final v? => v as String,
      _ => throw const FormatException('reference'),
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
    authors: switch (json['authors']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('authors'),
    },
    description: switch (json['description']) {
      null => null,
      final v => v as String,
    },
    firstPublishedYear: switch (json['firstPublishedYear']) {
      null => null,
      final v => (v as num).toInt(),
    },
    subjects: switch (json['subjects']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('subjects'),
    },
    isbn13: switch (json['isbn13']) {
      null => null,
      final v => v as String,
    },
    pageCount: switch (json['pageCount']) {
      null => null,
      final v => (v as num).toInt(),
    },
    link: switch (json['link']) {
      null => null,
      final v => v as String,
    },
  );

  final String reference;
  final String? title;
  final List<String> authors;
  final String? description;
  final int? firstPublishedYear;
  final List<String> subjects;
  final String? isbn13;
  final int? pageCount;
  final String? link;

  Json toJson() => {
    'reference': reference,
    'title': title == null ? null : title!,
    'authors': authors,
    'description': description == null ? null : description!,
    'firstPublishedYear': firstPublishedYear == null
        ? null
        : firstPublishedYear!,
    'subjects': subjects,
    'isbn13': isbn13 == null ? null : isbn13!,
    'pageCount': pageCount == null ? null : pageCount!,
    'link': link == null ? null : link!,
  };
}

final class Suggestions {
  const Suggestions({required this.suggestions});

  factory Suggestions.fromJson(Json json) => Suggestions(
    suggestions: switch (json['suggestions']) {
      final v? => [for (final e in v as List) Suggestion.fromJson(e as Json)],
      _ => throw const FormatException('suggestions'),
    },
  );

  final List<Suggestion> suggestions;

  Json toJson() => {
    'suggestions': [for (final e in suggestions) e.toJson()],
  };
}

final class SuggestionsAccepted {
  const SuggestionsAccepted({
    required this.accepted,
    required this.changed,
    this.removed,
    this.stale,
  });

  factory SuggestionsAccepted.fromJson(Json json) => SuggestionsAccepted(
    accepted: switch (json['accepted']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('accepted'),
    },
    changed: switch (json['changed']) {
      final v? => [for (final e in v as List) ReaderNote.fromJson(e as Json)],
      _ => throw const FormatException('changed'),
    },
    removed: switch (json['removed']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    stale: switch (json['stale']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final List<String> accepted;
  final List<ReaderNote> changed;
  final List<String>? removed;
  final List<String>? stale;

  Json toJson() => {
    'accepted': accepted,
    'changed': [for (final e in changed) e.toJson()],
    if (removed != null) 'removed': removed!,
    if (stale != null) 'stale': stale!,
  };
}

final class TelemetryCollector {
  const TelemetryCollector({
    required this.address,
    required this.hasKey,
    this.sentAt,
    this.problem,
  });

  factory TelemetryCollector.fromJson(Json json) => TelemetryCollector(
    address: switch (json['address']) {
      final v? => v as String,
      _ => throw const FormatException('address'),
    },
    hasKey: switch (json['hasKey']) {
      final v? => v as bool,
      _ => throw const FormatException('hasKey'),
    },
    sentAt: switch (json['sentAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => v as String,
    },
  );

  final String address;
  final bool hasKey;
  final int? sentAt;
  final String? problem;

  Json toJson() => {
    'address': address,
    'hasKey': hasKey,
    if (sentAt != null) 'sentAt': sentAt!,
    if (problem != null) 'problem': problem!,
  };
}

final class TelemetryCollectorInput {
  const TelemetryCollectorInput({required this.address, this.key});

  factory TelemetryCollectorInput.fromJson(Json json) =>
      TelemetryCollectorInput(
        address: switch (json['address']) {
          final v? => v as String,
          _ => throw const FormatException('address'),
        },
        key: switch (json['key']) {
          null => null,
          final v => v as String,
        },
      );

  final String address;
  final String? key;

  Json toJson() => {'address': address, if (key != null) 'key': key!};
}

final class TestChapter {
  const TestChapter({required this.number, this.title});

  factory TestChapter.fromJson(Json json) => TestChapter(
    number: switch (json['number']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('number'),
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
  );

  final int number;
  final String? title;

  Json toJson() => {'number': number, if (title != null) 'title': title!};
}

final class TestChoice {
  const TestChoice({
    required this.id,
    required this.text,
    this.chapter,
    this.name_,
  });

  factory TestChoice.fromJson(Json json) => TestChoice(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    name_: switch (json['name']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String id;
  final String text;
  final int? chapter;
  final int? name_;

  Json toJson() => {
    'id': id,
    'text': text,
    if (chapter != null) 'chapter': chapter!,
    if (name_ != null) 'name': name_!,
  };
}

final class TestJudge {
  const TestJudge({
    required this.operationId,
    required this.round,
    required this.question,
    required this.said,
  });

  factory TestJudge.fromJson(Json json) => TestJudge(
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
    round: switch (json['round']) {
      final v? => v as String,
      _ => throw const FormatException('round'),
    },
    question: switch (json['question']) {
      final v? => v as String,
      _ => throw const FormatException('question'),
    },
    said: switch (json['said']) {
      final v? => v as String,
      _ => throw const FormatException('said'),
    },
  );

  final String operationId;
  final String round;
  final String question;
  final String said;

  Json toJson() => {
    'operationId': operationId,
    'round': round,
    'question': question,
    'said': said,
  };
}

final class TestJudged {
  const TestJudged({required this.state, this.covered, this.left});

  factory TestJudged.fromJson(Json json) => TestJudged(
    state: switch (json['state']) {
      final v? => TestJudging.fromJson(v),
      _ => throw const FormatException('state'),
    },
    covered: switch (json['covered']) {
      null => null,
      final v => [for (final e in v as List) CatchUpLine.fromJson(e as Json)],
    },
    left: switch (json['left']) {
      null => null,
      final v => [for (final e in v as List) CatchUpLine.fromJson(e as Json)],
    },
  );

  final TestJudging state;
  final List<CatchUpLine>? covered;
  final List<CatchUpLine>? left;

  Json toJson() => {
    'state': state.toJson(),
    if (covered != null) 'covered': [for (final e in covered!) e.toJson()],
    if (left != null) 'left': [for (final e in left!) e.toJson()],
  };
}

enum TestJudging {
  making('making'),
  ready('ready'),
  none('none'),
  failed('failed');

  const TestJudging(this.wire);
  final String wire;

  static TestJudging fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown TestJudging: $value'),
  );

  String toJson() => wire;
}

enum TestKind {
  order('order'),
  voice('voice'),
  place('place'),
  words('words');

  const TestKind(this.wire);
  final String wire;

  static TestKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown TestKind: $value'),
  );

  String toJson() => wire;
}

final class TestName {
  const TestName({required this.title, this.part});

  factory TestName.fromJson(Json json) => TestName(
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    part: switch (json['part']) {
      null => null,
      final v => v as String,
    },
  );

  final String title;
  final String? part;

  Json toJson() => {'title': title, if (part != null) 'part': part!};
}

final class TestQuestion {
  const TestQuestion({
    required this.id,
    required this.kind,
    required this.choices,
    required this.answer,
    required this.from,
    this.lit,
    this.prompt,
    this.chapter,
    this.name_,
    this.judged,
  });

  factory TestQuestion.fromJson(Json json) => TestQuestion(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    kind: switch (json['kind']) {
      final v? => TestKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    choices: switch (json['choices']) {
      final v? => [for (final e in v as List) TestChoice.fromJson(e as Json)],
      _ => throw const FormatException('choices'),
    },
    answer: switch (json['answer']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('answer'),
    },
    from: switch (json['from']) {
      final v? => StudySource.fromJson(v as Json),
      _ => throw const FormatException('from'),
    },
    lit: switch (json['lit']) {
      null => null,
      final v => TestSpan.fromJson(v as Json),
    },
    prompt: switch (json['prompt']) {
      null => null,
      final v => v as String,
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    name_: switch (json['name']) {
      null => null,
      final v => (v as num).toInt(),
    },
    judged: switch (json['judged']) {
      null => null,
      final v => v as bool,
    },
  );

  final String id;
  final TestKind kind;
  final List<TestChoice> choices;
  final List<String> answer;
  final StudySource from;
  final TestSpan? lit;
  final String? prompt;
  final int? chapter;
  final int? name_;
  final bool? judged;

  Json toJson() => {
    'id': id,
    'kind': kind.toJson(),
    'choices': [for (final e in choices) e.toJson()],
    'answer': answer,
    'from': from.toJson(),
    if (lit != null) 'lit': lit!.toJson(),
    if (prompt != null) 'prompt': prompt!,
    if (chapter != null) 'chapter': chapter!,
    if (name_ != null) 'name': name_!,
    if (judged != null) 'judged': judged!,
  };
}

final class TestRound {
  const TestRound({
    required this.round,
    required this.chapters,
    this.names,
    required this.questions,
  });

  factory TestRound.fromJson(Json json) => TestRound(
    round: switch (json['round']) {
      final v? => v as String,
      _ => throw const FormatException('round'),
    },
    chapters: switch (json['chapters']) {
      final v? => [for (final e in v as List) TestChapter.fromJson(e as Json)],
      _ => throw const FormatException('chapters'),
    },
    names: switch (json['names']) {
      null => null,
      final v => [for (final e in v as List) TestName.fromJson(e as Json)],
    },
    questions: switch (json['questions']) {
      final v? => [for (final e in v as List) TestQuestion.fromJson(e as Json)],
      _ => throw const FormatException('questions'),
    },
  );

  final String round;
  final List<TestChapter> chapters;
  final List<TestName>? names;
  final List<TestQuestion> questions;

  Json toJson() => {
    'round': round,
    'chapters': [for (final e in chapters) e.toJson()],
    if (names != null) 'names': [for (final e in names!) e.toJson()],
    'questions': [for (final e in questions) e.toJson()],
  };
}

final class TestSpan {
  const TestSpan({required this.start, required this.end});

  factory TestSpan.fromJson(Json json) => TestSpan(
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
  );

  final int start;
  final int end;

  Json toJson() => {'start': start, 'end': end};
}

final class TextBlock {
  const TextBlock({required this.descriptor, required this.text});

  factory TextBlock.fromJson(Json json) => TextBlock(
    descriptor: switch (json['descriptor']) {
      final v? => BlockDescriptor.fromJson(v as Json),
      _ => throw const FormatException('descriptor'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
  );

  final BlockDescriptor descriptor;
  final String text;

  Json toJson() => {'descriptor': descriptor.toJson(), 'text': text};
}

enum TidyAbout {
  author('author'),
  series('series');

  const TidyAbout(this.wire);
  final String wire;

  static TidyAbout fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown TidyAbout: $value'),
  );

  String toJson() => wire;
}

enum TidyCertainty {
  spelling('spelling'),
  likely('likely'),
  guess('guess');

  const TidyCertainty(this.wire);
  final String wire;

  static TidyCertainty fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown TidyCertainty: $value'),
  );

  String toJson() => wire;
}

final class TidyChoice {
  const TidyChoice({required this.id, this.stays});

  factory TidyChoice.fromJson(Json json) => TidyChoice(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    stays: switch (json['stays']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String? stays;

  Json toJson() => {'id': id, if (stays != null) 'stays': stays!};
}

final class TidyJoin {
  const TidyJoin({required this.suggestions});

  factory TidyJoin.fromJson(Json json) => TidyJoin(
    suggestions: switch (json['suggestions']) {
      final v? => [for (final e in v as List) TidyChoice.fromJson(e as Json)],
      _ => throw const FormatException('suggestions'),
    },
  );

  final List<TidyChoice> suggestions;

  Json toJson() => {
    'suggestions': [for (final e in suggestions) e.toJson()],
  };
}

enum TidyOutcome {
  joined('joined'),
  apart('apart');

  const TidyOutcome(this.wire);
  final String wire;

  static TidyOutcome fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown TidyOutcome: $value'),
  );

  String toJson() => wire;
}

final class TidyReason {
  const TidyReason({required this.kind, this.number, this.source});

  factory TidyReason.fromJson(Json json) => TidyReason(
    kind: switch (json['kind']) {
      final v? => TidyReasonKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    number: switch (json['number']) {
      null => null,
      final v => (v as num).toInt(),
    },
    source: switch (json['source']) {
      null => null,
      final v => v as String,
    },
  );

  final TidyReasonKind kind;
  final int? number;
  final String? source;

  Json toJson() => {
    'kind': kind.toJson(),
    if (number != null) 'number': number!,
    if (source != null) 'source': source!,
  };
}

enum TidyReasonKind {
  spelling('spelling'),
  shortened('shortened'),
  turned('turned'),
  name_('name'),
  author('author'),
  fills('fills'),
  source('source');

  const TidyReasonKind(this.wire);
  final String wire;

  static TidyReasonKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown TidyReasonKind: $value'),
  );

  String toJson() => wire;
}

final class TidySide {
  const TidySide({
    required this.id,
    required this.name_,
    required this.books,
    required this.covers,
    required this.titles,
  });

  factory TidySide.fromJson(Json json) => TidySide(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    books: switch (json['books']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('books'),
    },
    covers: switch (json['covers']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('covers'),
    },
    titles: switch (json['titles']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('titles'),
    },
  );

  final String id;
  final String name_;
  final int books;
  final List<String> covers;
  final List<String> titles;

  Json toJson() => {
    'id': id,
    'name': name_,
    'books': books,
    'covers': covers,
    'titles': titles,
  };
}

final class TidyStep {
  const TidyStep({
    required this.id,
    required this.about,
    required this.outcome,
    required this.name_,
    required this.names,
    required this.books,
    required this.at,
  });

  factory TidyStep.fromJson(Json json) => TidyStep(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    about: switch (json['about']) {
      final v? => TidyAbout.fromJson(v),
      _ => throw const FormatException('about'),
    },
    outcome: switch (json['outcome']) {
      final v? => TidyOutcome.fromJson(v),
      _ => throw const FormatException('outcome'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    names: switch (json['names']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('names'),
    },
    books: switch (json['books']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('books'),
    },
    at: switch (json['at']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('at'),
    },
  );

  final String id;
  final TidyAbout about;
  final TidyOutcome outcome;
  final String name_;
  final List<String> names;
  final int books;
  final int at;

  Json toJson() => {
    'id': id,
    'about': about.toJson(),
    'outcome': outcome.toJson(),
    'name': name_,
    'names': names,
    'books': books,
    'at': at,
  };
}

final class TidySuggestion {
  const TidySuggestion({
    required this.id,
    required this.about,
    required this.certainty,
    required this.sides,
    required this.stays,
    required this.why,
  });

  factory TidySuggestion.fromJson(Json json) => TidySuggestion(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    about: switch (json['about']) {
      final v? => TidyAbout.fromJson(v),
      _ => throw const FormatException('about'),
    },
    certainty: switch (json['certainty']) {
      final v? => TidyCertainty.fromJson(v),
      _ => throw const FormatException('certainty'),
    },
    sides: switch (json['sides']) {
      final v? => [for (final e in v as List) TidySide.fromJson(e as Json)],
      _ => throw const FormatException('sides'),
    },
    stays: switch (json['stays']) {
      final v? => v as String,
      _ => throw const FormatException('stays'),
    },
    why: switch (json['why']) {
      final v? => [for (final e in v as List) TidyReason.fromJson(e as Json)],
      _ => throw const FormatException('why'),
    },
  );

  final String id;
  final TidyAbout about;
  final TidyCertainty certainty;
  final List<TidySide> sides;
  final String stays;
  final List<TidyReason> why;

  Json toJson() => {
    'id': id,
    'about': about.toJson(),
    'certainty': certainty.toJson(),
    'sides': [for (final e in sides) e.toJson()],
    'stays': stays,
    'why': [for (final e in why) e.toJson()],
  };
}

final class TrialChoice {
  const TrialChoice({required this.id, required this.label});

  factory TrialChoice.fromJson(Json json) => TrialChoice(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    label: switch (json['label']) {
      final v? => v as String,
      _ => throw const FormatException('label'),
    },
  );

  final String id;
  final String label;

  Json toJson() => {'id': id, 'label': label};
}

final class TrustedAdminDevice {
  const TrustedAdminDevice({
    required this.id,
    this.name_,
    required this.kind,
    required this.trustedAt,
    this.lastActiveAt,
    required this.current,
  });

  factory TrustedAdminDevice.fromJson(Json json) => TrustedAdminDevice(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      null => null,
      final v => v as String,
    },
    kind: switch (json['kind']) {
      final v? => SignedInDeviceKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    trustedAt: switch (json['trustedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('trustedAt'),
    },
    lastActiveAt: switch (json['lastActiveAt']) {
      null => null,
      final v => (v as num).toInt(),
    },
    current: switch (json['current']) {
      final v? => v as bool,
      _ => throw const FormatException('current'),
    },
  );

  final String id;
  final String? name_;
  final SignedInDeviceKind kind;
  final int trustedAt;
  final int? lastActiveAt;
  final bool current;

  Json toJson() => {
    'id': id,
    if (name_ != null) 'name': name_!,
    'kind': kind.toJson(),
    'trustedAt': trustedAt,
    if (lastActiveAt != null) 'lastActiveAt': lastActiveAt!,
    'current': current,
  };
}

final class TrustedAdminDevices {
  const TrustedAdminDevices({this.account, required this.devices});

  factory TrustedAdminDevices.fromJson(Json json) => TrustedAdminDevices(
    account: switch (json['account']) {
      null => null,
      final v => v as String,
    },
    devices: switch (json['devices']) {
      final v? => [
        for (final e in v as List) TrustedAdminDevice.fromJson(e as Json),
      ],
      _ => throw const FormatException('devices'),
    },
  );

  final String? account;
  final List<TrustedAdminDevice> devices;

  Json toJson() => {
    if (account != null) 'account': account!,
    'devices': [for (final e in devices) e.toJson()],
  };
}

final class UpNextOrder {
  const UpNextOrder({required this.books});

  factory UpNextOrder.fromJson(Json json) => UpNextOrder(
    books: switch (json['books']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('books'),
    },
  );

  final List<String> books;

  Json toJson() => {'books': books};
}

final class UpdateMetadataScheduleRequest {
  const UpdateMetadataScheduleRequest({
    required this.etag,
    this.paused,
    this.localTime,
    this.dayOfWeek,
    this.zoneId,
  });

  factory UpdateMetadataScheduleRequest.fromJson(Json json) =>
      UpdateMetadataScheduleRequest(
        etag: switch (json['etag']) {
          final v? => v as String,
          _ => throw const FormatException('etag'),
        },
        paused: switch (json['paused']) {
          null => null,
          final v => v as bool,
        },
        localTime: switch (json['localTime']) {
          null => null,
          final v => v as String,
        },
        dayOfWeek: switch (json['dayOfWeek']) {
          null => null,
          final v => (v as num).toInt(),
        },
        zoneId: switch (json['zoneId']) {
          null => null,
          final v => v as String,
        },
      );

  final String etag;
  final bool? paused;
  final String? localTime;
  final int? dayOfWeek;
  final String? zoneId;

  Json toJson() => {
    'etag': etag,
    if (paused != null) 'paused': paused!,
    if (localTime != null) 'localTime': localTime!,
    if (dayOfWeek != null) 'dayOfWeek': dayOfWeek!,
    if (zoneId != null) 'zoneId': zoneId!,
  };
}

final class UsageSpend {
  const UsageSpend({
    required this.provider,
    required this.currency,
    required this.spent,
    required this.perTask,
    required this.daily,
  });

  factory UsageSpend.fromJson(Json json) => UsageSpend(
    provider: switch (json['provider']) {
      final v? => v as String,
      _ => throw const FormatException('provider'),
    },
    currency: switch (json['currency']) {
      final v? => v as String,
      _ => throw const FormatException('currency'),
    },
    spent: switch (json['spent']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('spent'),
    },
    perTask: switch (json['perTask']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('perTask'),
    },
    daily: switch (json['daily']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('daily'),
    },
  );

  final String provider;
  final String currency;
  final int spent;
  final int perTask;
  final int daily;

  Json toJson() => {
    'provider': provider,
    'currency': currency,
    'spent': spent,
    'perTask': perTask,
    'daily': daily,
  };
}

final class UsageSummaryLimits {
  const UsageSummaryLimits({this.daily, this.monthly});

  factory UsageSummaryLimits.fromJson(Json json) => UsageSummaryLimits(
    daily: switch (json['daily']) {
      null => null,
      final v => (v as num).toInt(),
    },
    monthly: switch (json['monthly']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int? daily;
  final int? monthly;

  Json toJson() => {
    if (daily != null) 'daily': daily!,
    if (monthly != null) 'monthly': monthly!,
  };
}

final class UsageSummaryCostsItem {
  const UsageSummaryCostsItem({
    required this.currency,
    required this.amount,
    this.estimated,
  });

  factory UsageSummaryCostsItem.fromJson(Json json) => UsageSummaryCostsItem(
    currency: switch (json['currency']) {
      final v? => v as String,
      _ => throw const FormatException('currency'),
    },
    amount: switch (json['amount']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('amount'),
    },
    estimated: switch (json['estimated']) {
      null => null,
      final v => v as bool,
    },
  );

  final String currency;
  final int amount;
  final bool? estimated;

  Json toJson() => {
    'currency': currency,
    'amount': amount,
    if (estimated != null) 'estimated': estimated!,
  };
}

final class UsageSummary {
  const UsageSummary({
    this.day,
    this.month,
    this.limits,
    this.uncertain,
    this.costs,
    this.unpriced,
    this.spend,
  });

  factory UsageSummary.fromJson(Json json) => UsageSummary(
    day: switch (json['day']) {
      null => null,
      final v => (v as num).toInt(),
    },
    month: switch (json['month']) {
      null => null,
      final v => (v as num).toInt(),
    },
    limits: switch (json['limits']) {
      null => null,
      final v => UsageSummaryLimits.fromJson(v as Json),
    },
    uncertain: switch (json['uncertain']) {
      null => null,
      final v => (v as num).toInt(),
    },
    costs: switch (json['costs']) {
      null => null,
      final v => [
        for (final e in v as List) UsageSummaryCostsItem.fromJson(e as Json),
      ],
    },
    unpriced: switch (json['unpriced']) {
      null => null,
      final v => (v as num).toInt(),
    },
    spend: switch (json['spend']) {
      null => null,
      final v => [for (final e in v as List) UsageSpend.fromJson(e as Json)],
    },
  );

  final int? day;
  final int? month;
  final UsageSummaryLimits? limits;
  final int? uncertain;
  final List<UsageSummaryCostsItem>? costs;
  final int? unpriced;
  final List<UsageSpend>? spend;

  Json toJson() => {
    if (day != null) 'day': day!,
    if (month != null) 'month': month!,
    if (limits != null) 'limits': limits!.toJson(),
    if (uncertain != null) 'uncertain': uncertain!,
    if (costs != null) 'costs': [for (final e in costs!) e.toJson()],
    if (unpriced != null) 'unpriced': unpriced!,
    if (spend != null) 'spend': [for (final e in spend!) e.toJson()],
  };
}

final class VideoBook {
  const VideoBook({
    required this.book,
    required this.title,
    this.author,
    required this.relation,
  });

  factory VideoBook.fromJson(Json json) => VideoBook(
    book: switch (json['book']) {
      final v? => v as String,
      _ => throw const FormatException('book'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    author: switch (json['author']) {
      null => null,
      final v => v as String,
    },
    relation: switch (json['relation']) {
      final v? => ScreenRelation.fromJson(v),
      _ => throw const FormatException('relation'),
    },
  );

  final String book;
  final String title;
  final String? author;
  final ScreenRelation relation;

  Json toJson() => {
    'book': book,
    'title': title,
    if (author != null) 'author': author!,
    'relation': relation.toJson(),
  };
}

final class VideoCard {
  const VideoCard({
    required this.work,
    required this.kind,
    required this.title,
    this.year,
    this.durationMs,
    required this.pictures,
    this.place,
    this.within,
  });

  factory VideoCard.fromJson(Json json) => VideoCard(
    work: switch (json['work']) {
      final v? => v as String,
      _ => throw const FormatException('work'),
    },
    kind: switch (json['kind']) {
      final v? => VideoKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    year: switch (json['year']) {
      null => null,
      final v => (v as num).toInt(),
    },
    durationMs: switch (json['durationMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    pictures: switch (json['pictures']) {
      final v? => [for (final e in v as List) VideoPicture.fromJson(e as Json)],
      _ => throw const FormatException('pictures'),
    },
    place: switch (json['place']) {
      null => null,
      final v => VideoPlace.fromJson(v as Json),
    },
    within: switch (json['within']) {
      null => null,
      final v => VideoWithin.fromJson(v as Json),
    },
  );

  final String work;
  final VideoKind kind;
  final String title;
  final int? year;
  final int? durationMs;
  final List<VideoPicture> pictures;
  final VideoPlace? place;
  final VideoWithin? within;

  Json toJson() => {
    'work': work,
    'kind': kind.toJson(),
    'title': title,
    if (year != null) 'year': year!,
    if (durationMs != null) 'durationMs': durationMs!,
    'pictures': [for (final e in pictures) e.toJson()],
    if (place != null) 'place': place!.toJson(),
    if (within != null) 'within': within!.toJson(),
  };
}

final class VideoCards {
  const VideoCards({required this.works});

  factory VideoCards.fromJson(Json json) => VideoCards(
    works: switch (json['works']) {
      final v? => [for (final e in v as List) VideoCard.fromJson(e as Json)],
      _ => throw const FormatException('works'),
    },
  );

  final List<VideoCard> works;

  Json toJson() => {
    'works': [for (final e in works) e.toJson()],
  };
}

final class VideoFile {
  const VideoFile({
    required this.mediaType,
    this.picture,
    required this.width,
    required this.height,
    required this.sounds,
  });

  factory VideoFile.fromJson(Json json) => VideoFile(
    mediaType: switch (json['mediaType']) {
      final v? => v as String,
      _ => throw const FormatException('mediaType'),
    },
    picture: switch (json['picture']) {
      null => null,
      final v => v as String,
    },
    width: switch (json['width']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('width'),
    },
    height: switch (json['height']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('height'),
    },
    sounds: switch (json['sounds']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('sounds'),
    },
  );

  final String mediaType;
  final String? picture;
  final int width;
  final int height;
  final List<String> sounds;

  Json toJson() => {
    'mediaType': mediaType,
    if (picture != null) 'picture': picture!,
    'width': width,
    'height': height,
    'sounds': sounds,
  };
}

final class VideoHistory {
  const VideoHistory({required this.watched});

  factory VideoHistory.fromJson(Json json) => VideoHistory(
    watched: switch (json['watched']) {
      final v? => [for (final e in v as List) VideoWatched.fromJson(e as Json)],
      _ => throw const FormatException('watched'),
    },
  );

  final List<VideoWatched> watched;

  Json toJson() => {
    'watched': [for (final e in watched) e.toJson()],
  };
}

enum VideoKind {
  film('film'),
  series('series'),
  season('season'),
  episode('episode');

  const VideoKind(this.wire);
  final String wire;

  static VideoKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown VideoKind: $value'),
  );

  String toJson() => wire;
}

final class VideoLine {
  const VideoLine({
    required this.startMs,
    required this.endMs,
    required this.text,
  });

  factory VideoLine.fromJson(Json json) => VideoLine(
    startMs: switch (json['startMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('startMs'),
    },
    endMs: switch (json['endMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('endMs'),
    },
    text: switch (json['text']) {
      final v? => v as String,
      _ => throw const FormatException('text'),
    },
  );

  final int startMs;
  final int endMs;
  final String text;

  Json toJson() => {'startMs': startMs, 'endMs': endMs, 'text': text};
}

final class VideoMark {
  const VideoMark({required this.startMs, this.title});

  factory VideoMark.fromJson(Json json) => VideoMark(
    startMs: switch (json['startMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('startMs'),
    },
    title: switch (json['title']) {
      null => null,
      final v => v as String,
    },
  );

  final int startMs;
  final String? title;

  Json toJson() => {'startMs': startMs, if (title != null) 'title': title!};
}

final class VideoOffTvChange {
  const VideoOffTvChange({required this.offTv});

  factory VideoOffTvChange.fromJson(Json json) => VideoOffTvChange(
    offTv: switch (json['offTv']) {
      final v? => v as bool,
      _ => throw const FormatException('offTv'),
    },
  );

  final bool offTv;

  Json toJson() => {'offTv': offTv};
}

enum VideoPart {
  main('main'),
  trailer('trailer');

  const VideoPart(this.wire);
  final String wire;

  static VideoPart fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown VideoPart: $value'),
  );

  String toJson() => wire;
}

final class VideoPicture {
  const VideoPicture({required this.kind, required this.version});

  factory VideoPicture.fromJson(Json json) => VideoPicture(
    kind: switch (json['kind']) {
      final v? => VideoPictureKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    version: switch (json['version']) {
      final v? => v as String,
      _ => throw const FormatException('version'),
    },
  );

  final VideoPictureKind kind;
  final String version;

  Json toJson() => {'kind': kind.toJson(), 'version': version};
}

enum VideoPictureKind {
  poster('poster'),
  backdrop('backdrop'),
  still('still');

  const VideoPictureKind(this.wire);
  final String wire;

  static VideoPictureKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown VideoPictureKind: $value'),
  );

  String toJson() => wire;
}

final class VideoPlace {
  const VideoPlace({
    required this.positionMs,
    this.durationMs,
    required this.going,
    required this.watched,
    required this.changedAt,
    this.device,
  });

  factory VideoPlace.fromJson(Json json) => VideoPlace(
    positionMs: switch (json['positionMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('positionMs'),
    },
    durationMs: switch (json['durationMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    going: switch (json['going']) {
      final v? => v as bool,
      _ => throw const FormatException('going'),
    },
    watched: switch (json['watched']) {
      final v? => v as bool,
      _ => throw const FormatException('watched'),
    },
    changedAt: switch (json['changedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('changedAt'),
    },
    device: switch (json['device']) {
      null => null,
      final v => v as String,
    },
  );

  final int positionMs;
  final int? durationMs;
  final bool going;
  final bool watched;
  final int changedAt;
  final String? device;

  Json toJson() => {
    'positionMs': positionMs,
    if (durationMs != null) 'durationMs': durationMs!,
    'going': going,
    'watched': watched,
    'changedAt': changedAt,
    if (device != null) 'device': device!,
  };
}

final class VideoPlay {
  const VideoPlay({
    required this.play,
    required this.address,
    required this.mediaType,
    required this.startMs,
    this.durationMs,
    required this.reportEverySeconds,
    required this.marks,
    this.subtitles,
    this.next,
  });

  factory VideoPlay.fromJson(Json json) => VideoPlay(
    play: switch (json['play']) {
      final v? => v as String,
      _ => throw const FormatException('play'),
    },
    address: switch (json['address']) {
      final v? => v as String,
      _ => throw const FormatException('address'),
    },
    mediaType: switch (json['mediaType']) {
      final v? => v as String,
      _ => throw const FormatException('mediaType'),
    },
    startMs: switch (json['startMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('startMs'),
    },
    durationMs: switch (json['durationMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
    reportEverySeconds: switch (json['reportEverySeconds']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('reportEverySeconds'),
    },
    marks: switch (json['marks']) {
      final v? => [for (final e in v as List) VideoMark.fromJson(e as Json)],
      _ => throw const FormatException('marks'),
    },
    subtitles: switch (json['subtitles']) {
      null => null,
      final v => [
        for (final e in v as List) VideoSubtitleFile.fromJson(e as Json),
      ],
    },
    next: switch (json['next']) {
      null => null,
      final v => VideoCard.fromJson(v as Json),
    },
  );

  final String play;
  final String address;
  final String mediaType;
  final int startMs;
  final int? durationMs;
  final int reportEverySeconds;
  final List<VideoMark> marks;
  final List<VideoSubtitleFile>? subtitles;
  final VideoCard? next;

  Json toJson() => {
    'play': play,
    'address': address,
    'mediaType': mediaType,
    'startMs': startMs,
    if (durationMs != null) 'durationMs': durationMs!,
    'reportEverySeconds': reportEverySeconds,
    'marks': [for (final e in marks) e.toJson()],
    if (subtitles != null)
      'subtitles': [for (final e in subtitles!) e.toJson()],
    if (next != null) 'next': next!.toJson(),
  };
}

final class VideoPlayRequest {
  const VideoPlayRequest({required this.part});

  factory VideoPlayRequest.fromJson(Json json) => VideoPlayRequest(
    part: switch (json['part']) {
      final v? => VideoPart.fromJson(v),
      _ => throw const FormatException('part'),
    },
  );

  final VideoPart part;

  Json toJson() => {'part': part.toJson()};
}

final class VideoReaders {
  const VideoReaders({required this.readers, this.section});

  factory VideoReaders.fromJson(Json json) => VideoReaders(
    readers: switch (json['readers']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('readers'),
    },
    section: switch (json['section']) {
      null => null,
      final v => v as String,
    },
  );

  final List<String> readers;
  final String? section;

  Json toJson() => {
    'readers': readers,
    if (section != null) 'section': section!,
  };
}

final class VideoReport {
  const VideoReport({required this.positionMs, this.durationMs});

  factory VideoReport.fromJson(Json json) => VideoReport(
    positionMs: switch (json['positionMs']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('positionMs'),
    },
    durationMs: switch (json['durationMs']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final int positionMs;
  final int? durationMs;

  Json toJson() => {
    'positionMs': positionMs,
    if (durationMs != null) 'durationMs': durationMs!,
  };
}

final class VideoSeason {
  const VideoSeason({
    required this.work,
    this.number,
    required this.title,
    required this.episodes,
  });

  factory VideoSeason.fromJson(Json json) => VideoSeason(
    work: switch (json['work']) {
      final v? => v as String,
      _ => throw const FormatException('work'),
    },
    number: switch (json['number']) {
      null => null,
      final v => (v as num).toInt(),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    episodes: switch (json['episodes']) {
      final v? => [for (final e in v as List) VideoCard.fromJson(e as Json)],
      _ => throw const FormatException('episodes'),
    },
  );

  final String work;
  final int? number;
  final String title;
  final List<VideoCard> episodes;

  Json toJson() => {
    'work': work,
    if (number != null) 'number': number!,
    'title': title,
    'episodes': [for (final e in episodes) e.toJson()],
  };
}

final class VideoShelf {
  const VideoShelf({
    required this.films,
    required this.series,
    required this.works,
    this.after,
  });

  factory VideoShelf.fromJson(Json json) => VideoShelf(
    films: switch (json['films']) {
      final v? => v as bool,
      _ => throw const FormatException('films'),
    },
    series: switch (json['series']) {
      final v? => v as bool,
      _ => throw const FormatException('series'),
    },
    works: switch (json['works']) {
      final v? => [for (final e in v as List) VideoCard.fromJson(e as Json)],
      _ => throw const FormatException('works'),
    },
    after: switch (json['after']) {
      null => null,
      final v => v as String,
    },
  );

  final bool films;
  final bool series;
  final List<VideoCard> works;
  final String? after;

  Json toJson() => {
    'films': films,
    'series': series,
    'works': [for (final e in works) e.toJson()],
    if (after != null) 'after': after!,
  };
}

final class VideoSubtitleFile {
  const VideoSubtitleFile({
    required this.id,
    required this.address,
    this.language,
    this.name_,
    this.forced,
    this.sounds,
  });

  factory VideoSubtitleFile.fromJson(Json json) => VideoSubtitleFile(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    address: switch (json['address']) {
      final v? => v as String,
      _ => throw const FormatException('address'),
    },
    language: switch (json['language']) {
      null => null,
      final v => v as String,
    },
    name_: switch (json['name']) {
      null => null,
      final v => v as String,
    },
    forced: switch (json['forced']) {
      null => null,
      final v => v as bool,
    },
    sounds: switch (json['sounds']) {
      null => null,
      final v => v as bool,
    },
  );

  final String id;
  final String address;
  final String? language;
  final String? name_;
  final bool? forced;
  final bool? sounds;

  Json toJson() => {
    'id': id,
    'address': address,
    if (language != null) 'language': language!,
    if (name_ != null) 'name': name_!,
    if (forced != null) 'forced': forced!,
    if (sounds != null) 'sounds': sounds!,
  };
}

final class VideoSubtitleTrack {
  const VideoSubtitleTrack({
    required this.id,
    this.language,
    this.name_,
    this.forced,
    this.sounds,
    required this.lines,
  });

  factory VideoSubtitleTrack.fromJson(Json json) => VideoSubtitleTrack(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    language: switch (json['language']) {
      null => null,
      final v => v as String,
    },
    name_: switch (json['name']) {
      null => null,
      final v => v as String,
    },
    forced: switch (json['forced']) {
      null => null,
      final v => v as bool,
    },
    sounds: switch (json['sounds']) {
      null => null,
      final v => v as bool,
    },
    lines: switch (json['lines']) {
      final v? => [for (final e in v as List) VideoLine.fromJson(e as Json)],
      _ => throw const FormatException('lines'),
    },
  );

  final String id;
  final String? language;
  final String? name_;
  final bool? forced;
  final bool? sounds;
  final List<VideoLine> lines;

  Json toJson() => {
    'id': id,
    if (language != null) 'language': language!,
    if (name_ != null) 'name': name_!,
    if (forced != null) 'forced': forced!,
    if (sounds != null) 'sounds': sounds!,
    'lines': [for (final e in lines) e.toJson()],
  };
}

final class VideoSubtitles {
  const VideoSubtitles({required this.tracks});

  factory VideoSubtitles.fromJson(Json json) => VideoSubtitles(
    tracks: switch (json['tracks']) {
      final v? => [
        for (final e in v as List) VideoSubtitleTrack.fromJson(e as Json),
      ],
      _ => throw const FormatException('tracks'),
    },
  );

  final List<VideoSubtitleTrack> tracks;

  Json toJson() => {
    'tracks': [for (final e in tracks) e.toJson()],
  };
}

final class VideoWatched {
  const VideoWatched({
    required this.card,
    required this.startedAt,
    required this.endedAt,
  });

  factory VideoWatched.fromJson(Json json) => VideoWatched(
    card: switch (json['card']) {
      final v? => VideoCard.fromJson(v as Json),
      _ => throw const FormatException('card'),
    },
    startedAt: switch (json['startedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('startedAt'),
    },
    endedAt: switch (json['endedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('endedAt'),
    },
  );

  final VideoCard card;
  final int startedAt;
  final int endedAt;

  Json toJson() => {
    'card': card.toJson(),
    'startedAt': startedAt,
    'endedAt': endedAt,
  };
}

final class VideoWatchedChange {
  const VideoWatchedChange({required this.watched});

  factory VideoWatchedChange.fromJson(Json json) => VideoWatchedChange(
    watched: switch (json['watched']) {
      final v? => v as bool,
      _ => throw const FormatException('watched'),
    },
  );

  final bool watched;

  Json toJson() => {'watched': watched};
}

final class VideoWithin {
  const VideoWithin({
    required this.series,
    required this.title,
    this.season,
    this.episode,
  });

  factory VideoWithin.fromJson(Json json) => VideoWithin(
    series: switch (json['series']) {
      final v? => v as String,
      _ => throw const FormatException('series'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    season: switch (json['season']) {
      null => null,
      final v => (v as num).toInt(),
    },
    episode: switch (json['episode']) {
      null => null,
      final v => (v as num).toInt(),
    },
  );

  final String series;
  final String title;
  final int? season;
  final int? episode;

  Json toJson() => {
    'series': series,
    'title': title,
    if (season != null) 'season': season!,
    if (episode != null) 'episode': episode!,
  };
}

final class VideoWork {
  const VideoWork({
    required this.card,
    this.summary,
    required this.genres,
    required this.trailer,
    this.file,
    required this.marks,
    required this.books,
    required this.seasons,
    this.next,
    required this.offTv,
  });

  factory VideoWork.fromJson(Json json) => VideoWork(
    card: switch (json['card']) {
      final v? => VideoCard.fromJson(v as Json),
      _ => throw const FormatException('card'),
    },
    summary: switch (json['summary']) {
      null => null,
      final v => v as String,
    },
    genres: switch (json['genres']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('genres'),
    },
    trailer: switch (json['trailer']) {
      final v? => v as bool,
      _ => throw const FormatException('trailer'),
    },
    file: switch (json['file']) {
      null => null,
      final v => VideoFile.fromJson(v as Json),
    },
    marks: switch (json['marks']) {
      final v? => [for (final e in v as List) VideoMark.fromJson(e as Json)],
      _ => throw const FormatException('marks'),
    },
    books: switch (json['books']) {
      final v? => [for (final e in v as List) VideoBook.fromJson(e as Json)],
      _ => throw const FormatException('books'),
    },
    seasons: switch (json['seasons']) {
      final v? => [for (final e in v as List) VideoSeason.fromJson(e as Json)],
      _ => throw const FormatException('seasons'),
    },
    next: switch (json['next']) {
      null => null,
      final v => v as String,
    },
    offTv: switch (json['offTv']) {
      final v? => v as bool,
      _ => throw const FormatException('offTv'),
    },
  );

  final VideoCard card;
  final String? summary;
  final List<String> genres;
  final bool trailer;
  final VideoFile? file;
  final List<VideoMark> marks;
  final List<VideoBook> books;
  final List<VideoSeason> seasons;
  final String? next;
  final bool offTv;

  Json toJson() => {
    'card': card.toJson(),
    if (summary != null) 'summary': summary!,
    'genres': genres,
    'trailer': trailer,
    if (file != null) 'file': file!.toJson(),
    'marks': [for (final e in marks) e.toJson()],
    'books': [for (final e in books) e.toJson()],
    'seasons': [for (final e in seasons) e.toJson()],
    if (next != null) 'next': next!,
    'offTv': offTv,
  };
}

enum ViewActionInputSlot {
  home('home'),
  bookDetail('book_detail'),
  settings('settings'),
  reader('reader');

  const ViewActionInputSlot(this.wire);
  final String wire;

  static ViewActionInputSlot fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown ViewActionInputSlot: $value'),
  );

  String toJson() => wire;
}

final class ViewActionInput {
  const ViewActionInput({
    required this.slot,
    required this.action,
    this.on,
    this.value,
    this.book,
    this.href,
  });

  factory ViewActionInput.fromJson(Json json) => ViewActionInput(
    slot: switch (json['slot']) {
      final v? => ViewActionInputSlot.fromJson(v),
      _ => throw const FormatException('slot'),
    },
    action: switch (json['action']) {
      final v? => v as String,
      _ => throw const FormatException('action'),
    },
    on: switch (json['on']) {
      null => null,
      final v => v as bool,
    },
    value: switch (json['value']) {
      null => null,
      final v => v as String,
    },
    book: switch (json['book']) {
      null => null,
      final v => v as String,
    },
    href: switch (json['href']) {
      null => null,
      final v => v as String,
    },
  );

  final ViewActionInputSlot slot;
  final String action;
  final bool? on;
  final String? value;
  final String? book;
  final String? href;

  Json toJson() => {
    'slot': slot.toJson(),
    'action': action,
    if (on != null) 'on': on!,
    if (value != null) 'value': value!,
    if (book != null) 'book': book!,
    if (href != null) 'href': href!,
  };
}

final class VoiceAction extends VoiceServerMessage {
  const VoiceAction({
    required this.action,
    this.turn,
    this.id,
    this.place,
    this.play,
  });

  factory VoiceAction.fromJson(Json json) => json['type'] != 'action'
      ? throw const FormatException('type')
      : VoiceAction(
          action: switch (json['action']) {
            final v? => v as String,
            _ => throw const FormatException('action'),
          },
          turn: switch (json['turn']) {
            null => null,
            final v => (v as num).toInt(),
          },
          id: switch (json['id']) {
            null => null,
            final v => v as String,
          },
          place: switch (json['place']) {
            null => null,
            final v => VoicePlace.fromJson(v as Json),
          },
          play: switch (json['play']) {
            null => null,
            final v => v as bool,
          },
        );

  final String action;
  final int? turn;
  final String? id;
  final VoicePlace? place;
  final bool? play;

  @override
  Json toJson() => {
    'type': 'action',
    'action': action,
    if (turn != null) 'turn': turn!,
    if (id != null) 'id': id!,
    if (place != null) 'place': place!.toJson(),
    if (play != null) 'play': play!,
  };
}

final class VoiceAgentChange {
  const VoiceAgentChange({
    required this.allowed,
    required this.destination,
    this.saves,
    this.chosen,
    this.voice,
  });

  factory VoiceAgentChange.fromJson(Json json) => VoiceAgentChange(
    allowed: switch (json['allowed']) {
      final v? => v as bool,
      _ => throw const FormatException('allowed'),
    },
    destination: switch (json['destination']) {
      final v? => v as String,
      _ => throw const FormatException('destination'),
    },
    saves: switch (json['saves']) {
      null => null,
      final v => v as bool,
    },
    chosen: switch (json['chosen']) {
      null => null,
      final v => v as bool,
    },
    voice: switch (json['voice']) {
      null => null,
      final v => v as String,
    },
  );

  final bool allowed;
  final String destination;
  final bool? saves;
  final bool? chosen;
  final String? voice;

  Json toJson() => {
    'allowed': allowed,
    'destination': destination,
    if (saves != null) 'saves': saves!,
    if (chosen != null) 'chosen': chosen!,
    if (voice != null) 'voice': voice!,
  };
}

final class VoiceAgentInfo {
  const VoiceAgentInfo({
    required this.id,
    required this.name_,
    required this.destination,
    this.provider,
    this.account,
    this.kept,
    required this.paidBy,
    this.problem,
    this.reason,
    this.turnOn,
    this.answeredBy,
    this.question,
    this.allowed,
    this.saves,
    required this.languages,
    required this.voices,
    this.voice,
    this.samples,
    required this.typed,
    required this.interrupts,
    required this.actions,
    this.purposes,
    this.speaksFirst,
  });

  factory VoiceAgentInfo.fromJson(Json json) => VoiceAgentInfo(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    destination: switch (json['destination']) {
      final v? => v as String,
      _ => throw const FormatException('destination'),
    },
    provider: switch (json['provider']) {
      null => null,
      final v => v as String,
    },
    account: switch (json['account']) {
      null => null,
      final v => v as String,
    },
    kept: switch (json['kept']) {
      null => null,
      final v => v as String,
    },
    paidBy: switch (json['paidBy']) {
      final v? => PluginPayer.fromJson(v),
      _ => throw const FormatException('paidBy'),
    },
    problem: switch (json['problem']) {
      null => null,
      final v => VoiceProblem.fromJson(v),
    },
    reason: switch (json['reason']) {
      null => null,
      final v => v as String,
    },
    turnOn: switch (json['turnOn']) {
      null => null,
      final v => OwnerVoice.fromJson(v as Json),
    },
    answeredBy: switch (json['answeredBy']) {
      null => null,
      final v => v as String,
    },
    question: switch (json['question']) {
      null => null,
      final v => v as bool,
    },
    allowed: switch (json['allowed']) {
      null => null,
      final v => v as bool,
    },
    saves: switch (json['saves']) {
      null => null,
      final v => v as bool,
    },
    languages: switch (json['languages']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('languages'),
    },
    voices: switch (json['voices']) {
      final v? => [for (final e in v as List) SpeechVoice.fromJson(e as Json)],
      _ => throw const FormatException('voices'),
    },
    voice: switch (json['voice']) {
      null => null,
      final v => v as String,
    },
    samples: switch (json['samples']) {
      null => null,
      final v => v as bool,
    },
    typed: switch (json['typed']) {
      final v? => v as bool,
      _ => throw const FormatException('typed'),
    },
    interrupts: switch (json['interrupts']) {
      final v? => v as bool,
      _ => throw const FormatException('interrupts'),
    },
    actions: switch (json['actions']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('actions'),
    },
    purposes: switch (json['purposes']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    speaksFirst: switch (json['speaksFirst']) {
      null => null,
      final v => v as bool,
    },
  );

  final String id;
  final String name_;
  final String destination;
  final String? provider;
  final String? account;
  final String? kept;
  final PluginPayer paidBy;
  final VoiceProblem? problem;
  final String? reason;
  final OwnerVoice? turnOn;
  final String? answeredBy;
  final bool? question;
  final bool? allowed;
  final bool? saves;
  final List<String> languages;
  final List<SpeechVoice> voices;
  final String? voice;
  final bool? samples;
  final bool typed;
  final bool interrupts;
  final List<String> actions;
  final List<String>? purposes;
  final bool? speaksFirst;

  Json toJson() => {
    'id': id,
    'name': name_,
    'destination': destination,
    if (provider != null) 'provider': provider!,
    if (account != null) 'account': account!,
    if (kept != null) 'kept': kept!,
    'paidBy': paidBy.toJson(),
    if (problem != null) 'problem': problem!.toJson(),
    if (reason != null) 'reason': reason!,
    if (turnOn != null) 'turnOn': turnOn!.toJson(),
    if (answeredBy != null) 'answeredBy': answeredBy!,
    if (question != null) 'question': question!,
    if (allowed != null) 'allowed': allowed!,
    if (saves != null) 'saves': saves!,
    'languages': languages,
    'voices': [for (final e in voices) e.toJson()],
    if (voice != null) 'voice': voice!,
    if (samples != null) 'samples': samples!,
    'typed': typed,
    'interrupts': interrupts,
    'actions': actions,
    if (purposes != null) 'purposes': purposes!,
    if (speaksFirst != null) 'speaksFirst': speaksFirst!,
  };
}

final class VoiceAgentName {
  const VoiceAgentName({
    required this.id,
    required this.name_,
    required this.destination,
    this.provider,
  });

  factory VoiceAgentName.fromJson(Json json) => VoiceAgentName(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    destination: switch (json['destination']) {
      final v? => v as String,
      _ => throw const FormatException('destination'),
    },
    provider: switch (json['provider']) {
      null => null,
      final v => v as String,
    },
  );

  final String id;
  final String name_;
  final String destination;
  final String? provider;

  Json toJson() => {
    'id': id,
    'name': name_,
    'destination': destination,
    if (provider != null) 'provider': provider!,
  };
}

final class VoiceAgents {
  const VoiceAgents({this.chosen, this.off, required this.agents});

  factory VoiceAgents.fromJson(Json json) => VoiceAgents(
    chosen: switch (json['chosen']) {
      null => null,
      final v => v as String,
    },
    off: switch (json['off']) {
      null => null,
      final v => v as bool,
    },
    agents: switch (json['agents']) {
      final v? => [
        for (final e in v as List) VoiceAgentInfo.fromJson(e as Json),
      ],
      _ => throw const FormatException('agents'),
    },
  );

  final String? chosen;
  final bool? off;
  final List<VoiceAgentInfo> agents;

  Json toJson() => {
    if (chosen != null) 'chosen': chosen!,
    if (off != null) 'off': off!,
    'agents': [for (final e in agents) e.toJson()],
  };
}

final class VoiceAnswer extends VoiceServerMessage {
  const VoiceAnswer({required this.text, required this.final_, this.answer});

  factory VoiceAnswer.fromJson(Json json) => json['type'] != 'answer'
      ? throw const FormatException('type')
      : VoiceAnswer(
          text: switch (json['text']) {
            final v? => v as String,
            _ => throw const FormatException('text'),
          },
          final_: switch (json['final']) {
            final v? => v as bool,
            _ => throw const FormatException('final'),
          },
          answer: switch (json['answer']) {
            null => null,
            final v => (v as num).toInt(),
          },
        );

  final String text;
  final bool final_;
  final int? answer;

  @override
  Json toJson() => {
    'type': 'answer',
    'text': text,
    'final': final_,
    if (answer != null) 'answer': answer!,
  };
}

final class VoiceAt extends VoiceClientMessage {
  const VoiceAt({required this.href, required this.offset});

  factory VoiceAt.fromJson(Json json) => json['type'] != 'place'
      ? throw const FormatException('type')
      : VoiceAt(
          href: switch (json['href']) {
            final v? => v as String,
            _ => throw const FormatException('href'),
          },
          offset: switch (json['offset']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('offset'),
          },
        );

  final String href;
  final int offset;

  @override
  Json toJson() => {'type': 'place', 'href': href, 'offset': offset};
}

enum VoiceAvailabilityCode {
  codexOperatorOnly('codex_operator_only'),
  codexVoiceOff('codex_voice_off'),
  codexVoiceUnavailable('codex_voice_unavailable'),
  voiceUnavailable('voice_unavailable'),
  voiceProgramOff('voice_program_off'),
  voiceOwnerOnly('voice_owner_only'),
  voiceConsentRequired('voice_consent_required'),
  signedOut('signed_out'),
  voiceOff('voice_off');

  const VoiceAvailabilityCode(this.wire);
  final String wire;

  static VoiceAvailabilityCode fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown VoiceAvailabilityCode: $value'),
  );

  String toJson() => wire;
}

final class VoiceAvailability {
  const VoiceAvailability({
    required this.available,
    required this.account,
    this.reason,
    this.code,
    this.purposes,
    this.speaksFirst,
  });

  factory VoiceAvailability.fromJson(Json json) => VoiceAvailability(
    available: switch (json['available']) {
      final v? => v as bool,
      _ => throw const FormatException('available'),
    },
    account: switch (json['account']) {
      final v? => v as String,
      _ => throw const FormatException('account'),
    },
    reason: switch (json['reason']) {
      null => null,
      final v => v as String,
    },
    code: switch (json['code']) {
      null => null,
      final v => VoiceAvailabilityCode.fromJson(v),
    },
    purposes: switch (json['purposes']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
    speaksFirst: switch (json['speaksFirst']) {
      null => null,
      final v => v as bool,
    },
  );

  final bool available;
  final String account;
  final String? reason;
  final VoiceAvailabilityCode? code;
  final List<String>? purposes;
  final bool? speaksFirst;

  Json toJson() => {
    'available': available,
    'account': account,
    if (reason != null) 'reason': reason!,
    if (code != null) 'code': code!.toJson(),
    if (purposes != null) 'purposes': purposes!,
    if (speaksFirst != null) 'speaksFirst': speaksFirst!,
  };
}

final class VoiceCancel extends VoiceClientMessage {
  const VoiceCancel();

  factory VoiceCancel.fromJson(Json json) => json['type'] != 'cancel'
      ? throw const FormatException('type')
      : VoiceCancel();

  @override
  Json toJson() => {'type': 'cancel'};
}

final class VoiceChooseReplies extends VoiceClientMessage {
  const VoiceChooseReplies({this.mode});

  factory VoiceChooseReplies.fromJson(Json json) => json['type'] != 'replies'
      ? throw const FormatException('type')
      : VoiceChooseReplies(
          mode: switch (json['mode']) {
            null => null,
            final v => VoiceReplies.fromJson(v),
          },
        );

  final VoiceReplies? mode;

  @override
  Json toJson() => {
    'type': 'replies',
    if (mode != null) 'mode': mode!.toJson(),
  };
}

sealed class VoiceClientMessage {
  const VoiceClientMessage();

  factory VoiceClientMessage.fromJson(Json json) => switch (json['type']) {
    'open' => VoiceOpen.fromJson(json),
    'listen' => VoiceListen.fromJson(json),
    'text' => VoiceText.fromJson(json),
    'cancel' => VoiceCancel.fromJson(json),
    'mute' => VoiceMute.fromJson(json),
    'replies' => VoiceChooseReplies.fromJson(json),
    'end' => VoiceEnd.fromJson(json),
    'place' => VoiceAt.fromJson(json),
    'performed' => VoicePerformed.fromJson(json),
    'confirm' => VoiceConfirm.fromJson(json),
    'touch' => VoiceTouch.fromJson(json),
    'played' => VoicePlayed.fromJson(json),
    'page' => VoicePage.fromJson(json),
    'painted' => VoicePainted.fromJson(json),
    final v => throw FormatException('Unknown VoiceClientMessage: $v'),
  };

  Json toJson();
}

final class VoiceConfirm extends VoiceClientMessage {
  const VoiceConfirm({required this.id, required this.yes});

  factory VoiceConfirm.fromJson(Json json) => json['type'] != 'confirm'
      ? throw const FormatException('type')
      : VoiceConfirm(
          id: switch (json['id']) {
            final v? => v as String,
            _ => throw const FormatException('id'),
          },
          yes: switch (json['yes']) {
            final v? => v as bool,
            _ => throw const FormatException('yes'),
          },
        );

  final String id;
  final bool yes;

  @override
  Json toJson() => {'type': 'confirm', 'id': id, 'yes': yes};
}

final class VoiceConnected extends VoiceServerMessage {
  const VoiceConnected({
    this.numbered,
    this.actions,
    this.live,
    this.shows,
    this.thinks,
    this.saves,
    this.pages,
    this.purpose,
    this.speaksFirst,
  });

  factory VoiceConnected.fromJson(Json json) => json['type'] != 'connected'
      ? throw const FormatException('type')
      : VoiceConnected(
          numbered: switch (json['numbered']) {
            null => null,
            final v => v as bool,
          },
          actions: switch (json['actions']) {
            null => null,
            final v => [for (final e in v as List) e as String],
          },
          live: switch (json['live']) {
            null => null,
            final v => v as bool,
          },
          shows: switch (json['shows']) {
            null => null,
            final v => v as bool,
          },
          thinks: switch (json['thinks']) {
            null => null,
            final v => v as bool,
          },
          saves: switch (json['saves']) {
            null => null,
            final v => v as bool,
          },
          pages: switch (json['pages']) {
            null => null,
            final v => v as bool,
          },
          purpose: switch (json['purpose']) {
            null => null,
            final v => v as String,
          },
          speaksFirst: switch (json['speaksFirst']) {
            null => null,
            final v => v as bool,
          },
        );

  final bool? numbered;
  final List<String>? actions;
  final bool? live;
  final bool? shows;
  final bool? thinks;
  final bool? saves;
  final bool? pages;
  final String? purpose;
  final bool? speaksFirst;

  @override
  Json toJson() => {
    'type': 'connected',
    if (numbered != null) 'numbered': numbered!,
    if (actions != null) 'actions': actions!,
    if (live != null) 'live': live!,
    if (shows != null) 'shows': shows!,
    if (thinks != null) 'thinks': thinks!,
    if (saves != null) 'saves': saves!,
    if (pages != null) 'pages': pages!,
    if (purpose != null) 'purpose': purpose!,
    if (speaksFirst != null) 'speaksFirst': speaksFirst!,
  };
}

final class VoiceDenied extends VoiceServerMessage {
  const VoiceDenied({required this.code, required this.reason});

  factory VoiceDenied.fromJson(Json json) => json['type'] != 'denied'
      ? throw const FormatException('type')
      : VoiceDenied(
          code: switch (json['code']) {
            final v? => v as String,
            _ => throw const FormatException('code'),
          },
          reason: switch (json['reason']) {
            final v? => v as String,
            _ => throw const FormatException('reason'),
          },
        );

  final String code;
  final String reason;

  @override
  Json toJson() => {'type': 'denied', 'code': code, 'reason': reason};
}

final class VoiceDropped extends VoiceServerMessage {
  const VoiceDropped({required this.code, required this.reason});

  factory VoiceDropped.fromJson(Json json) => json['type'] != 'dropped'
      ? throw const FormatException('type')
      : VoiceDropped(
          code: switch (json['code']) {
            final v? => v as String,
            _ => throw const FormatException('code'),
          },
          reason: switch (json['reason']) {
            final v? => v as String,
            _ => throw const FormatException('reason'),
          },
        );

  final String code;
  final String reason;

  @override
  Json toJson() => {'type': 'dropped', 'code': code, 'reason': reason};
}

final class VoiceEnd extends VoiceClientMessage {
  const VoiceEnd();

  factory VoiceEnd.fromJson(Json json) =>
      json['type'] != 'end' ? throw const FormatException('type') : VoiceEnd();

  @override
  Json toJson() => {'type': 'end'};
}

final class VoiceEnded extends VoiceServerMessage {
  const VoiceEnded({
    required this.reason,
    required this.seconds,
    this.turns,
    this.place,
  });

  factory VoiceEnded.fromJson(Json json) => json['type'] != 'ended'
      ? throw const FormatException('type')
      : VoiceEnded(
          reason: switch (json['reason']) {
            final v? => v as String,
            _ => throw const FormatException('reason'),
          },
          seconds: switch (json['seconds']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('seconds'),
          },
          turns: switch (json['turns']) {
            null => null,
            final v => (v as num).toInt(),
          },
          place: switch (json['place']) {
            null => null,
            final v => VoicePlace.fromJson(v as Json),
          },
        );

  final String reason;
  final int seconds;
  final int? turns;
  final VoicePlace? place;

  @override
  Json toJson() => {
    'type': 'ended',
    'reason': reason,
    'seconds': seconds,
    if (turns != null) 'turns': turns!,
    if (place != null) 'place': place!.toJson(),
  };
}

final class VoiceFirstAgent {
  const VoiceFirstAgent({this.agent});

  factory VoiceFirstAgent.fromJson(Json json) => VoiceFirstAgent(
    agent: switch (json['agent']) {
      null => null,
      final v => v as String,
    },
  );

  final String? agent;

  Json toJson() => {if (agent != null) 'agent': agent!};
}

final class VoiceHeard extends VoiceServerMessage {
  const VoiceHeard({
    required this.text,
    required this.final_,
    this.turn,
    this.cut,
  });

  factory VoiceHeard.fromJson(Json json) => json['type'] != 'heard'
      ? throw const FormatException('type')
      : VoiceHeard(
          text: switch (json['text']) {
            final v? => v as String,
            _ => throw const FormatException('text'),
          },
          final_: switch (json['final']) {
            final v? => v as bool,
            _ => throw const FormatException('final'),
          },
          turn: switch (json['turn']) {
            null => null,
            final v => (v as num).toInt(),
          },
          cut: switch (json['cut']) {
            null => null,
            final v => v as bool,
          },
        );

  final String text;
  final bool final_;
  final int? turn;
  final bool? cut;

  @override
  Json toJson() => {
    'type': 'heard',
    'text': text,
    'final': final_,
    if (turn != null) 'turn': turn!,
    if (cut != null) 'cut': cut!,
  };
}

final class VoiceListen extends VoiceClientMessage {
  const VoiceListen();

  factory VoiceListen.fromJson(Json json) => json['type'] != 'listen'
      ? throw const FormatException('type')
      : VoiceListen();

  @override
  Json toJson() => {'type': 'listen'};
}

final class VoiceLooking {
  const VoiceLooking({required this.chapter});

  factory VoiceLooking.fromJson(Json json) => VoiceLooking(
    chapter: switch (json['chapter']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('chapter'),
    },
  );

  final int chapter;

  Json toJson() => {'chapter': chapter};
}

final class VoiceMissed extends VoiceServerMessage {
  const VoiceMissed();

  factory VoiceMissed.fromJson(Json json) => json['type'] != 'missed'
      ? throw const FormatException('type')
      : VoiceMissed();

  @override
  Json toJson() => {'type': 'missed'};
}

final class VoiceMute extends VoiceClientMessage {
  const VoiceMute({this.fault, this.why});

  factory VoiceMute.fromJson(Json json) => json['type'] != 'mute'
      ? throw const FormatException('type')
      : VoiceMute(
          fault: switch (json['fault']) {
            null => null,
            final v => v as String,
          },
          why: switch (json['why']) {
            null => null,
            final v => VoiceMuteWhy.fromJson(v),
          },
        );

  final String? fault;
  final VoiceMuteWhy? why;

  @override
  Json toJson() => {
    'type': 'mute',
    if (fault != null) 'fault': fault!,
    if (why != null) 'why': why!.toJson(),
  };
}

enum VoiceMuteWhy {
  reader('reader'),
  choosing('choosing'),
  reading('reading'),
  sound('sound'),
  away('away'),
  interrupted('interrupted'),
  ended('ended'),
  refused('refused');

  const VoiceMuteWhy(this.wire);
  final String wire;

  static VoiceMuteWhy fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown VoiceMuteWhy: $value'),
  );

  String toJson() => wire;
}

final class VoiceOpen extends VoiceClientMessage {
  const VoiceOpen({
    this.bookId,
    this.href,
    this.offset,
    this.until,
    this.replies,
    this.agent,
    this.language,
    this.actions,
    this.numbered,
    this.tracked,
    this.live,
    this.shows,
    this.thinks,
    this.saves,
    this.thread,
    this.pages,
    this.purpose,
    this.page,
    this.block,
  });

  factory VoiceOpen.fromJson(Json json) => json['type'] != 'open'
      ? throw const FormatException('type')
      : VoiceOpen(
          bookId: switch (json['bookId']) {
            null => null,
            final v => v as String,
          },
          href: switch (json['href']) {
            null => null,
            final v => v as String,
          },
          offset: switch (json['offset']) {
            null => null,
            final v => (v as num).toInt(),
          },
          until: switch (json['until']) {
            null => null,
            final v => (v as num).toInt(),
          },
          replies: switch (json['replies']) {
            null => null,
            final v => VoiceReplies.fromJson(v),
          },
          agent: switch (json['agent']) {
            null => null,
            final v => v as String,
          },
          language: switch (json['language']) {
            null => null,
            final v => v as String,
          },
          actions: switch (json['actions']) {
            null => null,
            final v => [for (final e in v as List) e as String],
          },
          numbered: switch (json['numbered']) {
            null => null,
            final v => v as bool,
          },
          tracked: switch (json['tracked']) {
            null => null,
            final v => v as bool,
          },
          live: switch (json['live']) {
            null => null,
            final v => v as bool,
          },
          shows: switch (json['shows']) {
            null => null,
            final v => v as bool,
          },
          thinks: switch (json['thinks']) {
            null => null,
            final v => v as bool,
          },
          saves: switch (json['saves']) {
            null => null,
            final v => v as bool,
          },
          thread: switch (json['thread']) {
            null => null,
            final v => v as String,
          },
          pages: switch (json['pages']) {
            null => null,
            final v => v as bool,
          },
          purpose: switch (json['purpose']) {
            null => null,
            final v => VoicePurpose.fromJson(v),
          },
          page: switch (json['page']) {
            null => null,
            final v => v as String,
          },
          block: switch (json['block']) {
            null => null,
            final v => v as String,
          },
        );

  final String? bookId;
  final String? href;
  final int? offset;
  final int? until;
  final VoiceReplies? replies;
  final String? agent;
  final String? language;
  final List<String>? actions;
  final bool? numbered;
  final bool? tracked;
  final bool? live;
  final bool? shows;
  final bool? thinks;
  final bool? saves;
  final String? thread;
  final bool? pages;
  final VoicePurpose? purpose;
  final String? page;
  final String? block;

  @override
  Json toJson() => {
    'type': 'open',
    if (bookId != null) 'bookId': bookId!,
    if (href != null) 'href': href!,
    if (offset != null) 'offset': offset!,
    if (until != null) 'until': until!,
    if (replies != null) 'replies': replies!.toJson(),
    if (agent != null) 'agent': agent!,
    if (language != null) 'language': language!,
    if (actions != null) 'actions': actions!,
    if (numbered != null) 'numbered': numbered!,
    if (tracked != null) 'tracked': tracked!,
    if (live != null) 'live': live!,
    if (shows != null) 'shows': shows!,
    if (thinks != null) 'thinks': thinks!,
    if (saves != null) 'saves': saves!,
    if (thread != null) 'thread': thread!,
    if (pages != null) 'pages': pages!,
    if (purpose != null) 'purpose': purpose!.toJson(),
    if (page != null) 'page': page!,
    if (block != null) 'block': block!,
  };
}

enum VoiceOutOfSight {
  above('above'),
  below('below');

  const VoiceOutOfSight(this.wire);
  final String wire;

  static VoiceOutOfSight fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown VoiceOutOfSight: $value'),
  );

  String toJson() => wire;
}

final class VoiceOutcome extends VoiceServerMessage {
  const VoiceOutcome({
    required this.id,
    required this.action,
    required this.state,
    this.reason,
    this.place,
    this.playing,
    this.undo,
  });

  factory VoiceOutcome.fromJson(Json json) => json['type'] != 'outcome'
      ? throw const FormatException('type')
      : VoiceOutcome(
          id: switch (json['id']) {
            final v? => v as String,
            _ => throw const FormatException('id'),
          },
          action: switch (json['action']) {
            final v? => v as String,
            _ => throw const FormatException('action'),
          },
          state: switch (json['state']) {
            final v? => v as String,
            _ => throw const FormatException('state'),
          },
          reason: switch (json['reason']) {
            null => null,
            final v => v as String,
          },
          place: switch (json['place']) {
            null => null,
            final v => VoicePlace.fromJson(v as Json),
          },
          playing: switch (json['playing']) {
            null => null,
            final v => v as bool,
          },
          undo: switch (json['undo']) {
            null => null,
            final v => v as bool,
          },
        );

  final String id;
  final String action;
  final String state;
  final String? reason;
  final VoicePlace? place;
  final bool? playing;
  final bool? undo;

  @override
  Json toJson() => {
    'type': 'outcome',
    'id': id,
    'action': action,
    'state': state,
    if (reason != null) 'reason': reason!,
    if (place != null) 'place': place!.toJson(),
    if (playing != null) 'playing': playing!,
    if (undo != null) 'undo': undo!,
  };
}

final class VoicePage extends VoiceClientMessage {
  const VoicePage({this.page, this.block});

  factory VoicePage.fromJson(Json json) => json['type'] != 'page'
      ? throw const FormatException('type')
      : VoicePage(
          page: switch (json['page']) {
            null => null,
            final v => v as String,
          },
          block: switch (json['block']) {
            null => null,
            final v => v as String,
          },
        );

  final String? page;
  final String? block;

  @override
  Json toJson() => {
    'type': 'page',
    if (page != null) 'page': page!,
    if (block != null) 'block': block!,
  };
}

final class VoicePainted extends VoiceClientMessage {
  const VoicePainted({required this.number, this.outOfSight});

  factory VoicePainted.fromJson(Json json) => json['type'] != 'painted'
      ? throw const FormatException('type')
      : VoicePainted(
          number: switch (json['number']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('number'),
          },
          outOfSight: switch (json['outOfSight']) {
            null => null,
            final v => VoiceOutOfSight.fromJson(v),
          },
        );

  final int number;
  final VoiceOutOfSight? outOfSight;

  @override
  Json toJson() => {
    'type': 'painted',
    'number': number,
    if (outOfSight != null) 'outOfSight': outOfSight!.toJson(),
  };
}

final class VoicePerformed extends VoiceClientMessage {
  const VoicePerformed({
    required this.id,
    required this.done,
    this.href,
    this.offset,
    this.playing,
  });

  factory VoicePerformed.fromJson(Json json) => json['type'] != 'performed'
      ? throw const FormatException('type')
      : VoicePerformed(
          id: switch (json['id']) {
            final v? => v as String,
            _ => throw const FormatException('id'),
          },
          done: switch (json['done']) {
            final v? => v as bool,
            _ => throw const FormatException('done'),
          },
          href: switch (json['href']) {
            null => null,
            final v => v as String,
          },
          offset: switch (json['offset']) {
            null => null,
            final v => (v as num).toInt(),
          },
          playing: switch (json['playing']) {
            null => null,
            final v => v as bool,
          },
        );

  final String id;
  final bool done;
  final String? href;
  final int? offset;
  final bool? playing;

  @override
  Json toJson() => {
    'type': 'performed',
    'id': id,
    'done': done,
    if (href != null) 'href': href!,
    if (offset != null) 'offset': offset!,
    if (playing != null) 'playing': playing!,
  };
}

final class VoicePlace {
  const VoicePlace({required this.href, required this.offset});

  factory VoicePlace.fromJson(Json json) => VoicePlace(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    offset: switch (json['offset']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('offset'),
    },
  );

  final String href;
  final int offset;

  Json toJson() => {'href': href, 'offset': offset};
}

final class VoicePlayed extends VoiceClientMessage {
  const VoicePlayed({required this.answer, required this.at});

  factory VoicePlayed.fromJson(Json json) => json['type'] != 'played'
      ? throw const FormatException('type')
      : VoicePlayed(
          answer: switch (json['answer']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('answer'),
          },
          at: switch (json['at']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('at'),
          },
        );

  final int answer;
  final int at;

  @override
  Json toJson() => {'type': 'played', 'answer': answer, 'at': at};
}

enum VoiceProblem {
  off('off'),
  notForYou('not_for_you'),
  signedOut('signed_out'),
  unavailable('unavailable');

  const VoiceProblem(this.wire);
  final String wire;

  static VoiceProblem fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown VoiceProblem: $value'),
  );

  String toJson() => wire;
}

enum VoicePurpose {
  catchUp('catchUp'),
  remember('remember');

  const VoicePurpose(this.wire);
  final String wire;

  static VoicePurpose fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown VoicePurpose: $value'),
  );

  String toJson() => wire;
}

final class VoiceQuestion extends VoiceServerMessage {
  const VoiceQuestion({
    required this.id,
    required this.action,
    required this.place,
    this.ahead,
    this.words,
    this.quote,
  });

  factory VoiceQuestion.fromJson(Json json) => json['type'] != 'question'
      ? throw const FormatException('type')
      : VoiceQuestion(
          id: switch (json['id']) {
            final v? => v as String,
            _ => throw const FormatException('id'),
          },
          action: switch (json['action']) {
            final v? => v as String,
            _ => throw const FormatException('action'),
          },
          place: switch (json['place']) {
            final v? => VoicePlace.fromJson(v as Json),
            _ => throw const FormatException('place'),
          },
          ahead: switch (json['ahead']) {
            null => null,
            final v => v as bool,
          },
          words: switch (json['words']) {
            null => null,
            final v => v as String,
          },
          quote: switch (json['quote']) {
            null => null,
            final v => v as String,
          },
        );

  final String id;
  final String action;
  final VoicePlace place;
  final bool? ahead;
  final String? words;
  final String? quote;

  @override
  Json toJson() => {
    'type': 'question',
    'id': id,
    'action': action,
    'place': place.toJson(),
    if (ahead != null) 'ahead': ahead!,
    if (words != null) 'words': words!,
    if (quote != null) 'quote': quote!,
  };
}

final class VoiceReceipt {
  const VoiceReceipt({
    required this.id,
    required this.action,
    required this.target,
    required this.undone,
    required this.undoable,
  });

  factory VoiceReceipt.fromJson(Json json) => VoiceReceipt(
    id: switch (json['id']) {
      final v? => v as String,
      _ => throw const FormatException('id'),
    },
    action: switch (json['action']) {
      final v? => v as String,
      _ => throw const FormatException('action'),
    },
    target: switch (json['target']) {
      final v? => v as String,
      _ => throw const FormatException('target'),
    },
    undone: switch (json['undone']) {
      final v? => v as bool,
      _ => throw const FormatException('undone'),
    },
    undoable: switch (json['undoable']) {
      final v? => v as bool,
      _ => throw const FormatException('undoable'),
    },
  );

  final String id;
  final String action;
  final String target;
  final bool undone;
  final bool undoable;

  Json toJson() => {
    'id': id,
    'action': action,
    'target': target,
    'undone': undone,
    'undoable': undoable,
  };
}

enum VoiceReplies {
  spoken('spoken'),
  text('text');

  const VoiceReplies(this.wire);
  final String wire;

  static VoiceReplies fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown VoiceReplies: $value'),
  );

  String toJson() => wire;
}

final class VoiceSampleRequest {
  const VoiceSampleRequest({this.voice, this.language});

  factory VoiceSampleRequest.fromJson(Json json) => VoiceSampleRequest(
    voice: switch (json['voice']) {
      null => null,
      final v => v as String,
    },
    language: switch (json['language']) {
      null => null,
      final v => v as String,
    },
  );

  final String? voice;
  final String? language;

  Json toJson() => {
    if (voice != null) 'voice': voice!,
    if (language != null) 'language': language!,
  };
}

final class VoiceSaved extends VoiceServerMessage {
  const VoiceSaved({required this.thread});

  factory VoiceSaved.fromJson(Json json) => json['type'] != 'saved'
      ? throw const FormatException('type')
      : VoiceSaved(
          thread: switch (json['thread']) {
            final v? => v as String,
            _ => throw const FormatException('thread'),
          },
        );

  final String thread;

  @override
  Json toJson() => {'type': 'saved', 'thread': thread};
}

sealed class VoiceServerMessage {
  const VoiceServerMessage();

  factory VoiceServerMessage.fromJson(Json json) => switch (json['type']) {
    'connected' => VoiceConnected.fromJson(json),
    'heard' => VoiceHeard.fromJson(json),
    'missed' => VoiceMissed.fromJson(json),
    'answer' => VoiceAnswer.fromJson(json),
    'speaking' => VoiceSpeaking.fromJson(json),
    'stopped' => VoiceStopped.fromJson(json),
    'speech' => VoiceSpeech.fromJson(json),
    'action' => VoiceAction.fromJson(json),
    'question' => VoiceQuestion.fromJson(json),
    'unclear' => VoiceUnclear.fromJson(json),
    'outcome' => VoiceOutcome.fromJson(json),
    'show' => VoiceShow.fromJson(json),
    'working' => VoiceWorking.fromJson(json),
    'thinking' => VoiceThinking.fromJson(json),
    'step' => VoiceStep.fromJson(json),
    'saved' => VoiceSaved.fromJson(json),
    'wrote' => VoiceWrote.fromJson(json),
    'dropped' => VoiceDropped.fromJson(json),
    'denied' => VoiceDenied.fromJson(json),
    'ended' => VoiceEnded.fromJson(json),
    final v => throw FormatException('Unknown VoiceServerMessage: $v'),
  };

  Json toJson();
}

final class VoiceService {
  const VoiceService({
    required this.address,
    required this.hasKey,
    required this.hasCertificate,
    required this.model,
    required this.voices,
    this.agent,
    required this.agents,
    this.ownerVoices,
    this.plugin,
  });

  factory VoiceService.fromJson(Json json) => VoiceService(
    address: switch (json['address']) {
      final v? => v as String,
      _ => throw const FormatException('address'),
    },
    hasKey: switch (json['hasKey']) {
      final v? => v as bool,
      _ => throw const FormatException('hasKey'),
    },
    hasCertificate: switch (json['hasCertificate']) {
      final v? => v as bool,
      _ => throw const FormatException('hasCertificate'),
    },
    model: switch (json['model']) {
      final v? => v as String,
      _ => throw const FormatException('model'),
    },
    voices: switch (json['voices']) {
      final v? => [for (final e in v as List) e as String],
      _ => throw const FormatException('voices'),
    },
    agent: switch (json['agent']) {
      null => null,
      final v => v as String,
    },
    agents: switch (json['agents']) {
      final v? => [
        for (final e in v as List) VoiceAgentName.fromJson(e as Json),
      ],
      _ => throw const FormatException('agents'),
    },
    ownerVoices: switch (json['ownerVoices']) {
      null => null,
      final v => [for (final e in v as List) OwnerVoice.fromJson(e as Json)],
    },
    plugin: switch (json['plugin']) {
      null => null,
      final v => PluginNeed.fromJson(v as Json),
    },
  );

  final String address;
  final bool hasKey;
  final bool hasCertificate;
  final String model;
  final List<String> voices;
  final String? agent;
  final List<VoiceAgentName> agents;
  final List<OwnerVoice>? ownerVoices;
  final PluginNeed? plugin;

  Json toJson() => {
    'address': address,
    'hasKey': hasKey,
    'hasCertificate': hasCertificate,
    'model': model,
    'voices': voices,
    if (agent != null) 'agent': agent!,
    'agents': [for (final e in agents) e.toJson()],
    if (ownerVoices != null)
      'ownerVoices': [for (final e in ownerVoices!) e.toJson()],
    if (plugin != null) 'plugin': plugin!.toJson(),
  };
}

final class VoiceServiceChange {
  const VoiceServiceChange({
    required this.address,
    this.key,
    this.certificate,
    this.model,
    this.voices,
  });

  factory VoiceServiceChange.fromJson(Json json) => VoiceServiceChange(
    address: switch (json['address']) {
      final v? => v as String,
      _ => throw const FormatException('address'),
    },
    key: switch (json['key']) {
      null => null,
      final v => v as String,
    },
    certificate: switch (json['certificate']) {
      null => null,
      final v => v as String,
    },
    model: switch (json['model']) {
      null => null,
      final v => v as String,
    },
    voices: switch (json['voices']) {
      null => null,
      final v => [for (final e in v as List) e as String],
    },
  );

  final String address;
  final String? key;
  final String? certificate;
  final String? model;
  final List<String>? voices;

  Json toJson() => {
    'address': address,
    if (key != null) 'key': key!,
    if (certificate != null) 'certificate': certificate!,
    if (model != null) 'model': model!,
    if (voices != null) 'voices': voices!,
  };
}

final class VoiceShow extends VoiceServerMessage {
  const VoiceShow({
    required this.answer,
    required this.at,
    this.sound,
    required this.surface,
    this.source,
    required this.plain,
    this.chapter,
    this.quote,
    this.place,
    this.from,
    this.looking,
    this.messages,
  });

  factory VoiceShow.fromJson(Json json) => json['type'] != 'show'
      ? throw const FormatException('type')
      : VoiceShow(
          answer: switch (json['answer']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('answer'),
          },
          at: switch (json['at']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('at'),
          },
          sound: switch (json['sound']) {
            null => null,
            final v => (v as num).toInt(),
          },
          surface: switch (json['surface']) {
            final v? => v as String,
            _ => throw const FormatException('surface'),
          },
          source: switch (json['source']) {
            null => null,
            final v => v as String,
          },
          plain: switch (json['plain']) {
            final v? => v as String,
            _ => throw const FormatException('plain'),
          },
          chapter: switch (json['chapter']) {
            null => null,
            final v => (v as num).toInt(),
          },
          quote: switch (json['quote']) {
            null => null,
            final v => v as String,
          },
          place: switch (json['place']) {
            null => null,
            final v => VoiceSpan.fromJson(v as Json),
          },
          from: switch (json['from']) {
            null => null,
            final v => v as String,
          },
          looking: switch (json['looking']) {
            null => null,
            final v => VoiceLooking.fromJson(v as Json),
          },
          messages: switch (json['messages']) {
            null => null,
            final v => [for (final e in v as List) e as Object],
          },
        );

  final int answer;
  final int at;
  final int? sound;
  final String surface;
  final String? source;
  final String plain;
  final int? chapter;
  final String? quote;
  final VoiceSpan? place;
  final String? from;
  final VoiceLooking? looking;
  final List<Object>? messages;

  @override
  Json toJson() => {
    'type': 'show',
    'answer': answer,
    'at': at,
    if (sound != null) 'sound': sound!,
    'surface': surface,
    if (source != null) 'source': source!,
    'plain': plain,
    if (chapter != null) 'chapter': chapter!,
    if (quote != null) 'quote': quote!,
    if (place != null) 'place': place!.toJson(),
    if (from != null) 'from': from!,
    if (looking != null) 'looking': looking!.toJson(),
    if (messages != null) 'messages': messages!,
  };
}

final class VoiceSpan {
  const VoiceSpan({required this.href, required this.start, required this.end});

  factory VoiceSpan.fromJson(Json json) => VoiceSpan(
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
  );

  final String href;
  final int start;
  final int end;

  Json toJson() => {'href': href, 'start': start, 'end': end};
}

final class VoiceSpeaking extends VoiceServerMessage {
  const VoiceSpeaking({required this.answer});

  factory VoiceSpeaking.fromJson(Json json) => json['type'] != 'speaking'
      ? throw const FormatException('type')
      : VoiceSpeaking(
          answer: switch (json['answer']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('answer'),
          },
        );

  final int answer;

  @override
  Json toJson() => {'type': 'speaking', 'answer': answer};
}

final class VoiceSpeech extends VoiceServerMessage {
  const VoiceSpeech({required this.turn, required this.answer});

  factory VoiceSpeech.fromJson(Json json) => json['type'] != 'speech'
      ? throw const FormatException('type')
      : VoiceSpeech(
          turn: switch (json['turn']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('turn'),
          },
          answer: switch (json['answer']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('answer'),
          },
        );

  final int turn;
  final int answer;

  @override
  Json toJson() => {'type': 'speech', 'turn': turn, 'answer': answer};
}

final class VoiceStep extends VoiceServerMessage {
  const VoiceStep({required this.call});

  factory VoiceStep.fromJson(Json json) => json['type'] != 'step'
      ? throw const FormatException('type')
      : VoiceStep(
          call: switch (json['call']) {
            final v? => AiPart.fromJson(v as Json),
            _ => throw const FormatException('call'),
          },
        );

  final AiPart call;

  @override
  Json toJson() => {'type': 'step', 'call': call.toJson()};
}

final class VoiceStopped extends VoiceServerMessage {
  const VoiceStopped({required this.answer});

  factory VoiceStopped.fromJson(Json json) => json['type'] != 'stopped'
      ? throw const FormatException('type')
      : VoiceStopped(
          answer: switch (json['answer']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('answer'),
          },
        );

  final int answer;

  @override
  Json toJson() => {'type': 'stopped', 'answer': answer};
}

final class VoiceTest {
  const VoiceTest({
    required this.answer,
    required this.spoken,
    required this.millis,
  });

  factory VoiceTest.fromJson(Json json) => VoiceTest(
    answer: switch (json['answer']) {
      final v? => v as String,
      _ => throw const FormatException('answer'),
    },
    spoken: switch (json['spoken']) {
      final v? => v as bool,
      _ => throw const FormatException('spoken'),
    },
    millis: switch (json['millis']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('millis'),
    },
  );

  final String answer;
  final bool spoken;
  final int millis;

  Json toJson() => {'answer': answer, 'spoken': spoken, 'millis': millis};
}

final class VoiceText extends VoiceClientMessage {
  const VoiceText({this.text});

  factory VoiceText.fromJson(Json json) => json['type'] != 'text'
      ? throw const FormatException('type')
      : VoiceText(
          text: switch (json['text']) {
            null => null,
            final v => v as String,
          },
        );

  final String? text;

  @override
  Json toJson() => {'type': 'text', if (text != null) 'text': text!};
}

enum VoiceThinkingSource {
  raw('raw'),
  summary('summary');

  const VoiceThinkingSource(this.wire);
  final String wire;

  static VoiceThinkingSource fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown VoiceThinkingSource: $value'),
  );

  String toJson() => wire;
}

final class VoiceThinking extends VoiceServerMessage {
  const VoiceThinking({required this.text, required this.source});

  factory VoiceThinking.fromJson(Json json) => json['type'] != 'thinking'
      ? throw const FormatException('type')
      : VoiceThinking(
          text: switch (json['text']) {
            final v? => v as String,
            _ => throw const FormatException('text'),
          },
          source: switch (json['source']) {
            final v? => VoiceThinkingSource.fromJson(v),
            _ => throw const FormatException('source'),
          },
        );

  final String text;
  final VoiceThinkingSource source;

  @override
  Json toJson() => {
    'type': 'thinking',
    'text': text,
    'source': source.toJson(),
  };
}

final class VoiceTouch extends VoiceClientMessage {
  const VoiceTouch({
    required this.surface,
    required this.thing,
    this.value,
    this.words,
  });

  factory VoiceTouch.fromJson(Json json) => json['type'] != 'touch'
      ? throw const FormatException('type')
      : VoiceTouch(
          surface: switch (json['surface']) {
            final v? => v as String,
            _ => throw const FormatException('surface'),
          },
          thing: switch (json['thing']) {
            final v? => v as String,
            _ => throw const FormatException('thing'),
          },
          value: switch (json['value']) {
            null => null,
            final v => v as Object,
          },
          words: switch (json['words']) {
            null => null,
            final v => v as String,
          },
        );

  final String surface;
  final String thing;
  final Object? value;
  final String? words;

  @override
  Json toJson() => {
    'type': 'touch',
    'surface': surface,
    'thing': thing,
    if (value != null) 'value': value!,
    if (words != null) 'words': words!,
  };
}

final class VoiceUnclear extends VoiceServerMessage {
  const VoiceUnclear({required this.reason});

  factory VoiceUnclear.fromJson(Json json) => json['type'] != 'unclear'
      ? throw const FormatException('type')
      : VoiceUnclear(
          reason: switch (json['reason']) {
            final v? => v as String,
            _ => throw const FormatException('reason'),
          },
        );

  final String reason;

  @override
  Json toJson() => {'type': 'unclear', 'reason': reason};
}

final class VoiceWorking extends VoiceServerMessage {
  const VoiceWorking({required this.on, this.chapter});

  factory VoiceWorking.fromJson(Json json) => json['type'] != 'working'
      ? throw const FormatException('type')
      : VoiceWorking(
          on: switch (json['on']) {
            final v? => v as bool,
            _ => throw const FormatException('on'),
          },
          chapter: switch (json['chapter']) {
            null => null,
            final v => (v as num).toInt(),
          },
        );

  final bool on;
  final int? chapter;

  @override
  Json toJson() => {
    'type': 'working',
    'on': on,
    if (chapter != null) 'chapter': chapter!,
  };
}

final class VoiceWrote extends VoiceServerMessage {
  const VoiceWrote({
    required this.number,
    required this.page,
    required this.change,
    required this.revision,
  });

  factory VoiceWrote.fromJson(Json json) => json['type'] != 'wrote'
      ? throw const FormatException('type')
      : VoiceWrote(
          number: switch (json['number']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('number'),
          },
          page: switch (json['page']) {
            final v? => v as String,
            _ => throw const FormatException('page'),
          },
          change: switch (json['change']) {
            final v? => v as String,
            _ => throw const FormatException('change'),
          },
          revision: switch (json['revision']) {
            final v? => (v as num).toInt(),
            _ => throw const FormatException('revision'),
          },
        );

  final int number;
  final String page;
  final String change;
  final int revision;

  @override
  Json toJson() => {
    'type': 'wrote',
    'number': number,
    'page': page,
    'change': change,
    'revision': revision,
  };
}

final class WordLocation {
  const WordLocation({
    required this.edition,
    required this.href,
    required this.start,
    required this.end,
  });

  factory WordLocation.fromJson(Json json) => WordLocation(
    edition: switch (json['edition']) {
      final v? => v as String,
      _ => throw const FormatException('edition'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
  );

  final String edition;
  final String href;
  final int start;
  final int end;

  Json toJson() => {
    'edition': edition,
    'href': href,
    'start': start,
    'end': end,
  };
}

final class WordLookup {
  const WordLookup({
    required this.word,
    this.partOfSpeech,
    this.definition,
    this.definedBy,
    this.defineReason,
    this.translateTo,
    this.translation,
    this.sentenceTranslation,
    this.translateReason,
    this.upTo,
    this.count,
    this.firstChapter,
    this.moments,
    this.needsAccount = false,
  });

  factory WordLookup.fromJson(Json json) => WordLookup(
    word: switch (json['word']) {
      final v? => v as String,
      _ => throw const FormatException('word'),
    },
    partOfSpeech: switch (json['partOfSpeech']) {
      null => null,
      final v => v as String,
    },
    definition: switch (json['definition']) {
      null => null,
      final v => v as String,
    },
    definedBy: switch (json['definedBy']) {
      null => null,
      final v => v as String,
    },
    defineReason: switch (json['defineReason']) {
      null => null,
      final v => v as String,
    },
    translateTo: switch (json['translateTo']) {
      null => null,
      final v => v as String,
    },
    translation: switch (json['translation']) {
      null => null,
      final v => v as String,
    },
    sentenceTranslation: switch (json['sentenceTranslation']) {
      null => null,
      final v => v as String,
    },
    translateReason: switch (json['translateReason']) {
      null => null,
      final v => v as String,
    },
    upTo: switch (json['upTo']) {
      null => null,
      final v => (v as num).toInt(),
    },
    count: switch (json['count']) {
      null => null,
      final v => (v as num).toInt(),
    },
    firstChapter: switch (json['firstChapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    moments: switch (json['moments']) {
      null => null,
      final v => [for (final e in v as List) WordMoment.fromJson(e as Json)],
    },
    needsAccount: switch (json['needsAccount']) {
      null => false,
      final v => v as bool,
    },
  );

  final String word;
  final String? partOfSpeech;
  final String? definition;
  final String? definedBy;
  final String? defineReason;
  final String? translateTo;
  final String? translation;
  final String? sentenceTranslation;
  final String? translateReason;
  final int? upTo;
  final int? count;
  final int? firstChapter;
  final List<WordMoment>? moments;
  final bool needsAccount;

  Json toJson() => {
    'word': word,
    if (partOfSpeech != null) 'partOfSpeech': partOfSpeech!,
    if (definition != null) 'definition': definition!,
    if (definedBy != null) 'definedBy': definedBy!,
    if (defineReason != null) 'defineReason': defineReason!,
    if (translateTo != null) 'translateTo': translateTo!,
    if (translation != null) 'translation': translation!,
    if (sentenceTranslation != null)
      'sentenceTranslation': sentenceTranslation!,
    if (translateReason != null) 'translateReason': translateReason!,
    if (upTo != null) 'upTo': upTo!,
    if (count != null) 'count': count!,
    if (firstChapter != null) 'firstChapter': firstChapter!,
    if (moments != null) 'moments': [for (final e in moments!) e.toJson()],
    'needsAccount': needsAccount,
  };
}

final class WordMoment {
  const WordMoment({
    required this.chapter,
    required this.quote,
    required this.href,
    required this.start,
    required this.end,
  });

  factory WordMoment.fromJson(Json json) => WordMoment(
    chapter: switch (json['chapter']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('chapter'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
  );

  final int chapter;
  final String quote;
  final String href;
  final int start;
  final int end;

  Json toJson() => {
    'chapter': chapter,
    'quote': quote,
    'href': href,
    'start': start,
    'end': end,
  };
}

final class WordRequest {
  const WordRequest({
    this.location,
    this.operationId,
    this.choice,
    required this.word,
    this.sentence,
    this.translateTo,
    this.define,
    this.model,
  });

  factory WordRequest.fromJson(Json json) => WordRequest(
    location: switch (json['location']) {
      null => null,
      final v => WordLocation.fromJson(v as Json),
    },
    operationId: switch (json['operationId']) {
      null => null,
      final v => v as String,
    },
    choice: switch (json['choice']) {
      null => null,
      final v => v as String,
    },
    word: switch (json['word']) {
      final v? => v as String,
      _ => throw const FormatException('word'),
    },
    sentence: switch (json['sentence']) {
      null => null,
      final v => v as String,
    },
    translateTo: switch (json['translateTo']) {
      null => null,
      final v => v as String,
    },
    define: switch (json['define']) {
      null => null,
      final v => v as bool,
    },
    model: switch (json['model']) {
      null => null,
      final v => v as String,
    },
  );

  final WordLocation? location;
  final String? operationId;
  final String? choice;
  final String word;
  final String? sentence;
  final String? translateTo;
  final bool? define;
  final String? model;

  Json toJson() => {
    if (location != null) 'location': location!.toJson(),
    if (operationId != null) 'operationId': operationId!,
    if (choice != null) 'choice': choice!,
    'word': word,
    if (sentence != null) 'sentence': sentence!,
    if (translateTo != null) 'translateTo': translateTo!,
    if (define != null) 'define': define!,
    if (model != null) 'model': model!,
  };
}

enum WorkMatchesSuggestionsItemReason {
  file('file'),
  isbn('isbn'),
  titleAndAuthor('title_and_author'),
  title('title');

  const WorkMatchesSuggestionsItemReason(this.wire);
  final String wire;

  static WorkMatchesSuggestionsItemReason fromJson(Object? value) =>
      values.firstWhere(
        (v) => v.wire == value,
        orElse: () => throw FormatException(
          'Unknown WorkMatchesSuggestionsItemReason: $value',
        ),
      );

  String toJson() => wire;
}

final class WorkMatchesSuggestionsItem {
  const WorkMatchesSuggestionsItem({
    required this.a,
    required this.b,
    required this.reason,
    required this.sameLibrary,
  });

  factory WorkMatchesSuggestionsItem.fromJson(Json json) =>
      WorkMatchesSuggestionsItem(
        a: switch (json['a']) {
          final v? => MatchBook.fromJson(v as Json),
          _ => throw const FormatException('a'),
        },
        b: switch (json['b']) {
          final v? => MatchBook.fromJson(v as Json),
          _ => throw const FormatException('b'),
        },
        reason: switch (json['reason']) {
          final v? => WorkMatchesSuggestionsItemReason.fromJson(v),
          _ => throw const FormatException('reason'),
        },
        sameLibrary: switch (json['sameLibrary']) {
          final v? => v as bool,
          _ => throw const FormatException('sameLibrary'),
        },
      );

  final MatchBook a;
  final MatchBook b;
  final WorkMatchesSuggestionsItemReason reason;
  final bool sameLibrary;

  Json toJson() => {
    'a': a.toJson(),
    'b': b.toJson(),
    'reason': reason.toJson(),
    'sameLibrary': sameLibrary,
  };
}

enum WorkMatchesLinksItemLink {
  identifier('identifier'),
  hash('hash');

  const WorkMatchesLinksItemLink(this.wire);
  final String wire;

  static WorkMatchesLinksItemLink fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () =>
        throw FormatException('Unknown WorkMatchesLinksItemLink: $value'),
  );

  String toJson() => wire;
}

final class WorkMatchesLinksItem {
  const WorkMatchesLinksItem({
    required this.work,
    required this.copy,
    required this.title,
    required this.library,
    required this.joined,
    required this.link,
    required this.linkedAt,
  });

  factory WorkMatchesLinksItem.fromJson(Json json) => WorkMatchesLinksItem(
    work: switch (json['work']) {
      final v? => v as String,
      _ => throw const FormatException('work'),
    },
    copy: switch (json['copy']) {
      final v? => v as String,
      _ => throw const FormatException('copy'),
    },
    title: switch (json['title']) {
      final v? => v as String,
      _ => throw const FormatException('title'),
    },
    library: switch (json['library']) {
      final v? => v as String,
      _ => throw const FormatException('library'),
    },
    joined: switch (json['joined']) {
      final v? => v as String,
      _ => throw const FormatException('joined'),
    },
    link: switch (json['link']) {
      final v? => WorkMatchesLinksItemLink.fromJson(v),
      _ => throw const FormatException('link'),
    },
    linkedAt: switch (json['linkedAt']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('linkedAt'),
    },
  );

  final String work;
  final String copy;
  final String title;
  final String library;
  final String joined;
  final WorkMatchesLinksItemLink link;
  final int linkedAt;

  Json toJson() => {
    'work': work,
    'copy': copy,
    'title': title,
    'library': library,
    'joined': joined,
    'link': link.toJson(),
    'linkedAt': linkedAt,
  };
}

enum WorkMatchesDecisionsItemDecision {
  same('same'),
  different('different');

  const WorkMatchesDecisionsItemDecision(this.wire);
  final String wire;

  static WorkMatchesDecisionsItemDecision fromJson(Object? value) =>
      values.firstWhere(
        (v) => v.wire == value,
        orElse: () => throw FormatException(
          'Unknown WorkMatchesDecisionsItemDecision: $value',
        ),
      );

  String toJson() => wire;
}

final class WorkMatchesDecisionsItem {
  const WorkMatchesDecisionsItem({
    required this.a,
    required this.b,
    required this.decision,
    this.decidedBy,
    required this.decidedAt,
  });

  factory WorkMatchesDecisionsItem.fromJson(Json json) =>
      WorkMatchesDecisionsItem(
        a: switch (json['a']) {
          final v? => MatchBook.fromJson(v as Json),
          _ => throw const FormatException('a'),
        },
        b: switch (json['b']) {
          final v? => MatchBook.fromJson(v as Json),
          _ => throw const FormatException('b'),
        },
        decision: switch (json['decision']) {
          final v? => WorkMatchesDecisionsItemDecision.fromJson(v),
          _ => throw const FormatException('decision'),
        },
        decidedBy: switch (json['decidedBy']) {
          null => null,
          final v => v as String,
        },
        decidedAt: switch (json['decidedAt']) {
          final v? => (v as num).toInt(),
          _ => throw const FormatException('decidedAt'),
        },
      );

  final MatchBook a;
  final MatchBook b;
  final WorkMatchesDecisionsItemDecision decision;
  final String? decidedBy;
  final int decidedAt;

  Json toJson() => {
    'a': a.toJson(),
    'b': b.toJson(),
    'decision': decision.toJson(),
    if (decidedBy != null) 'decidedBy': decidedBy!,
    'decidedAt': decidedAt,
  };
}

final class WorkMatches {
  const WorkMatches({
    required this.suggestions,
    required this.links,
    required this.decisions,
  });

  factory WorkMatches.fromJson(Json json) => WorkMatches(
    suggestions: switch (json['suggestions']) {
      final v? => [
        for (final e in v as List)
          WorkMatchesSuggestionsItem.fromJson(e as Json),
      ],
      _ => throw const FormatException('suggestions'),
    },
    links: switch (json['links']) {
      final v? => [
        for (final e in v as List) WorkMatchesLinksItem.fromJson(e as Json),
      ],
      _ => throw const FormatException('links'),
    },
    decisions: switch (json['decisions']) {
      final v? => [
        for (final e in v as List) WorkMatchesDecisionsItem.fromJson(e as Json),
      ],
      _ => throw const FormatException('decisions'),
    },
  );

  final List<WorkMatchesSuggestionsItem> suggestions;
  final List<WorkMatchesLinksItem> links;
  final List<WorkMatchesDecisionsItem> decisions;

  Json toJson() => {
    'suggestions': [for (final e in suggestions) e.toJson()],
    'links': [for (final e in links) e.toJson()],
    'decisions': [for (final e in decisions) e.toJson()],
  };
}

final class WorkPair {
  const WorkPair({this.same, required this.a, required this.b});

  factory WorkPair.fromJson(Json json) => WorkPair(
    same: switch (json['same']) {
      null => null,
      final v => v as bool,
    },
    a: switch (json['a']) {
      final v? => v as String,
      _ => throw const FormatException('a'),
    },
    b: switch (json['b']) {
      final v? => v as String,
      _ => throw const FormatException('b'),
    },
  );

  final bool? same;
  final String a;
  final String b;

  Json toJson() => {if (same != null) 'same': same!, 'a': a, 'b': b};
}

final class WorkSplit {
  const WorkSplit({required this.work});

  factory WorkSplit.fromJson(Json json) => WorkSplit(
    work: switch (json['work']) {
      final v? => v as String,
      _ => throw const FormatException('work'),
    },
  );

  final String work;

  Json toJson() => {'work': work};
}

final class XrayDescription {
  const XrayDescription({
    required this.name_,
    required this.offer,
    required this.operationId,
  });

  factory XrayDescription.fromJson(Json json) => XrayDescription(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    offer: switch (json['offer']) {
      final v? => XrayOffer.fromJson(v as Json),
      _ => throw const FormatException('offer'),
    },
    operationId: switch (json['operationId']) {
      final v? => v as String,
      _ => throw const FormatException('operationId'),
    },
  );

  final String name_;
  final XrayOffer offer;
  final String operationId;

  Json toJson() => {
    'name': name_,
    'offer': offer.toJson(),
    'operationId': operationId,
  };
}

enum XrayEntryKind {
  person('person'),
  place('place');

  const XrayEntryKind(this.wire);
  final String wire;

  static XrayEntryKind fromJson(Object? value) => values.firstWhere(
    (v) => v.wire == value,
    orElse: () => throw FormatException('Unknown XrayEntryKind: $value'),
  );

  String toJson() => wire;
}

final class XrayEntry {
  const XrayEntry({
    required this.name_,
    required this.kind,
    required this.mentions,
    required this.total,
    required this.firstChapter,
  });

  factory XrayEntry.fromJson(Json json) => XrayEntry(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    kind: switch (json['kind']) {
      final v? => XrayEntryKind.fromJson(v),
      _ => throw const FormatException('kind'),
    },
    mentions: switch (json['mentions']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('mentions'),
    },
    total: switch (json['total']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('total'),
    },
    firstChapter: switch (json['firstChapter']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('firstChapter'),
    },
  );

  final String name_;
  final XrayEntryKind kind;
  final int mentions;
  final int total;
  final int firstChapter;

  Json toJson() => {
    'name': name_,
    'kind': kind.toJson(),
    'mentions': mentions,
    'total': total,
    'firstChapter': firstChapter,
  };
}

final class XrayIndex {
  const XrayIndex({
    this.upTo,
    required this.scope,
    this.chapter,
    this.entries,
    this.behind,
  });

  factory XrayIndex.fromJson(Json json) => XrayIndex(
    upTo: switch (json['upTo']) {
      null => null,
      final v => (v as num).toInt(),
    },
    scope: switch (json['scope']) {
      final v? => v as String,
      _ => throw const FormatException('scope'),
    },
    chapter: switch (json['chapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    entries: switch (json['entries']) {
      null => null,
      final v => [for (final e in v as List) XrayEntry.fromJson(e as Json)],
    },
    behind: switch (json['behind']) {
      null => null,
      final v => v as bool,
    },
  );

  final int? upTo;
  final String scope;
  final int? chapter;
  final List<XrayEntry>? entries;
  final bool? behind;

  Json toJson() => {
    if (upTo != null) 'upTo': upTo!,
    'scope': scope,
    if (chapter != null) 'chapter': chapter!,
    if (entries != null) 'entries': [for (final e in entries!) e.toJson()],
    if (behind != null) 'behind': behind!,
  };
}

final class XrayLink {
  const XrayLink({required this.name_, required this.together});

  factory XrayLink.fromJson(Json json) => XrayLink(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    together: switch (json['together']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('together'),
    },
  );

  final String name_;
  final int together;

  Json toJson() => {'name': name_, 'together': together};
}

final class XrayMoment {
  const XrayMoment({
    required this.chapter,
    required this.quote,
    required this.href,
    required this.start,
    required this.end,
  });

  factory XrayMoment.fromJson(Json json) => XrayMoment(
    chapter: switch (json['chapter']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('chapter'),
    },
    quote: switch (json['quote']) {
      final v? => v as String,
      _ => throw const FormatException('quote'),
    },
    href: switch (json['href']) {
      final v? => v as String,
      _ => throw const FormatException('href'),
    },
    start: switch (json['start']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('start'),
    },
    end: switch (json['end']) {
      final v? => (v as num).toInt(),
      _ => throw const FormatException('end'),
    },
  );

  final int chapter;
  final String quote;
  final String href;
  final int start;
  final int end;

  Json toJson() => {
    'chapter': chapter,
    'quote': quote,
    'href': href,
    'start': start,
    'end': end,
  };
}

final class XrayOffer {
  const XrayOffer({required this.model, required this.proof});

  factory XrayOffer.fromJson(Json json) => XrayOffer(
    model: switch (json['model']) {
      final v? => v as String,
      _ => throw const FormatException('model'),
    },
    proof: switch (json['proof']) {
      final v? => v as String,
      _ => throw const FormatException('proof'),
    },
  );

  final String model;
  final String proof;

  Json toJson() => {'model': model, 'proof': proof};
}

final class XrayPerson {
  const XrayPerson({
    required this.name_,
    required this.kind,
    this.upTo,
    this.total,
    this.firstChapter,
    this.chapters,
    this.connections,
    this.moments,
    this.offer,
    this.about,
  });

  factory XrayPerson.fromJson(Json json) => XrayPerson(
    name_: switch (json['name']) {
      final v? => v as String,
      _ => throw const FormatException('name'),
    },
    kind: switch (json['kind']) {
      final v? => v as String,
      _ => throw const FormatException('kind'),
    },
    upTo: switch (json['upTo']) {
      null => null,
      final v => (v as num).toInt(),
    },
    total: switch (json['total']) {
      null => null,
      final v => (v as num).toInt(),
    },
    firstChapter: switch (json['firstChapter']) {
      null => null,
      final v => (v as num).toInt(),
    },
    chapters: switch (json['chapters']) {
      null => null,
      final v => [for (final e in v as List) (e as num).toInt()],
    },
    connections: switch (json['connections']) {
      null => null,
      final v => [for (final e in v as List) XrayLink.fromJson(e as Json)],
    },
    moments: switch (json['moments']) {
      null => null,
      final v => [for (final e in v as List) XrayMoment.fromJson(e as Json)],
    },
    offer: switch (json['offer']) {
      null => null,
      final v => XrayOffer.fromJson(v as Json),
    },
    about: switch (json['about']) {
      null => null,
      final v => AskAnswer.fromJson(v as Json),
    },
  );

  final String name_;
  final String kind;
  final int? upTo;
  final int? total;
  final int? firstChapter;
  final List<int>? chapters;
  final List<XrayLink>? connections;
  final List<XrayMoment>? moments;
  final XrayOffer? offer;
  final AskAnswer? about;

  Json toJson() => {
    'name': name_,
    'kind': kind,
    if (upTo != null) 'upTo': upTo!,
    if (total != null) 'total': total!,
    if (firstChapter != null) 'firstChapter': firstChapter!,
    if (chapters != null) 'chapters': chapters!,
    if (connections != null)
      'connections': [for (final e in connections!) e.toJson()],
    if (moments != null) 'moments': [for (final e in moments!) e.toJson()],
    if (offer != null) 'offer': offer!.toJson(),
    if (about != null) 'about': about!.toJson(),
  };
}
