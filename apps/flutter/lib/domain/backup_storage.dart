import 'wire_values.dart';

class CopyShare {
  const CopyShare(this.done, this.total);

  static CopyShare? from(Json? row) => row == null
      ? null
      : CopyShare(row['done'] as int? ?? 0, row['total'] as int? ?? 0);

  final int done, total;

  double? get share => total > 0 ? (done / total).clamp(0.0, 1.0) : null;
}

class CopyTrouble {
  const CopyTrouble(this.reason, this.advice);

  static CopyTrouble? from(Json? row) => switch (row?['reason']) {
    final String reason => CopyTrouble(reason, row?['advice'] as String?),
    _ => null,
  };

  final String reason;
  final String? advice;
}

class BackupStorage {
  BackupStorage.from(Json data)
    : address = data['address'] as String? ?? '',
      bucket = data['bucket'] as String? ?? '',
      region = data['region'] as String? ?? '',
      keyId = data['keyId'] as String? ?? '',
      on = data['on'] == true,
      unconfirmed = data['unconfirmed'] == true,
      lastMade = (data['last'] as Json?)?['madeAt'] as int?,
      sending = CopyShare.from(data['sending'] as Json?),
      trouble = CopyTrouble.from(data['problem'] as Json?),
      goneAt = data['goneAt'] as int?;

  static const _mentioned = 7 * 86400;

  final String address, bucket, region, keyId;
  final bool on, unconfirmed;
  final int? lastMade, goneAt;
  final CopyShare? sending;
  final CopyTrouble? trouble;

  bool lostOne(DateTime now) =>
      goneAt != null &&
      now.millisecondsSinceEpoch ~/ 1000 - goneAt! < _mentioned;
}

class StoredCopy {
  StoredCopy.from(Json row)
    : id = row['copy'] as String,
      madeAt = row['madeAt'] as int,
      bytes = row['bytes'] as int? ?? 0,
      books = row['books'] as int? ?? 0,
      complete = row['complete'] == true;

  final String id;
  final int madeAt, bytes, books;
  final bool complete;
}

List<String> recoveryKeyLines(String key, {required int beside}) {
  final groups = key.split('-');
  String line(int i) => groups.skip(i).take(beside).join('-');
  return [
    for (var i = 0; i < groups.length; i += beside)
      i + beside < groups.length ? '${line(i)}-' : line(i),
  ];
}
