import 'dart:convert';
import 'dart:typed_data';

import 'chat_draft.dart';
import 'wire_values.dart' show Json;

enum LockPhase { off, unlocked, locked }

class AppLock {
  const AppLock._(
    this.phase, {
    this.always = false,
    this.away = false,
    this.prompting = false,
    this.offered = false,
  });
  const AppLock.off() : this._(LockPhase.off);
  const AppLock.opened({required bool always})
    : this._(LockPhase.locked, always: always);
  const AppLock.chosen({required bool always})
    : this._(LockPhase.unlocked, always: always);

  static const patience = Duration(minutes: 5);
  final LockPhase phase;
  final bool always, away, prompting, offered;
  bool get locked => phase == LockPhase.locked;
  bool get offersBiometrics => locked && !away && !prompting && !offered;

  AppLock _with({
    LockPhase? phase,
    bool? always,
    bool? away,
    bool? prompting,
    bool? offered,
  }) => AppLock._(
    phase ?? this.phase,
    always: always ?? this.always,
    away: away ?? this.away,
    prompting: prompting ?? this.prompting,
    offered: offered ?? this.offered,
  );

  AppLock _closed() => _with(phase: LockPhase.locked, offered: false);

  AppLock left() {
    if (phase == LockPhase.off || away) return this;
    if (prompting) return _with(away: true);
    return always
        ? _closed()._with(away: true)
        : _with(away: true, offered: false);
  }

  AppLock returned(Duration? gone) {
    if (!away) return this;
    final back = _with(away: false);
    if (phase != LockPhase.unlocked) return back;
    return gone == null || gone.isNegative || gone >= patience
        ? back._closed()
        : back;
  }

  AppLock asked() => phase == LockPhase.off || prompting
      ? this
      : _with(prompting: true, offered: true);

  AppLock answered({required bool passed}) {
    if (!prompting) return this;
    final done = _with(prompting: false);
    if (passed) return done.accepted();
    return !locked && always && away ? done._closed() : done;
  }

  AppLock accepted() => locked ? _with(phase: LockPhase.unlocked) : this;

  AppLock choose({required bool always}) => _with(always: always);

  @override
  bool operator ==(Object other) =>
      other is AppLock &&
      other.phase == phase &&
      other.always == always &&
      other.away == away &&
      other.prompting == prompting &&
      other.offered == offered;
  @override
  int get hashCode => Object.hash(phase, always, away, prompting, offered);
}

class LockAttempts {
  const LockAttempts([this.failures = 0, this.last = Duration.zero]);
  final int failures;
  final Duration last;

  static const waits = [
    Duration.zero,
    Duration.zero,
    Duration(seconds: 5),
    Duration(seconds: 15),
    Duration(seconds: 30),
    Duration(minutes: 1),
    Duration(minutes: 5),
    Duration(minutes: 15),
    Duration(hours: 1),
  ];

  Duration get wait => failures == 0
      ? Duration.zero
      : waits[(failures > waits.length ? waits.length : failures) - 1];

  LockAttempts failed(Duration now) => LockAttempts(failures + 1, now);

  LockAttempts restarted(Duration now) =>
      now < last ? LockAttempts(failures, now) : this;

  Duration remaining(Duration now) {
    if (now < last) return wait;
    final left = wait - (now - last);
    return left.isNegative ? Duration.zero : left;
  }
}

const passwordMinimum = 6, passwordMaximum = 128;

bool isLockCode(String password) => RegExp(r'^[0-9]{6}$').hasMatch(password);

bool allowedPassword(String password) =>
    password.runes.length >= passwordMinimum &&
    password.runes.length <= passwordMaximum;

bool sameBytes(List<int> a, List<int> b) {
  if (a.length != b.length) return false;
  var different = 0;
  for (var i = 0; i < a.length; i++) {
    different |= a[i] ^ b[i];
  }
  return different == 0;
}

class LockRecord {
  const LockRecord({
    required this.salt,
    required this.check,
    required this.rounds,
    required this.code,
    this.always = false,
    this.biometricCheck,
    this.attempts = const LockAttempts(),
  });
  static const costliest = 10000000;
  final Uint8List salt, check;
  final int rounds;
  final bool code, always;
  final Uint8List? biometricCheck;
  final LockAttempts attempts;
  bool get biometrics => biometricCheck != null;

  LockRecord change({
    bool? always,
    LockAttempts? attempts,
    Uint8List? Function()? biometricCheck,
  }) => LockRecord(
    salt: salt,
    check: check,
    rounds: rounds,
    code: code,
    always: always ?? this.always,
    attempts: attempts ?? this.attempts,
    biometricCheck: biometricCheck == null
        ? this.biometricCheck
        : biometricCheck(),
  );

  String encode() => jsonEncode({
    'version': 1,
    'salt': base64Encode(salt),
    'check': base64Encode(check),
    'rounds': rounds,
    'code': code,
    'always': always,
    if (biometricCheck case final value?) 'biometrics': base64Encode(value),
    'failures': attempts.failures,
    'last': attempts.last.inMilliseconds,
  });

  static LockRecord decode(String source) {
    const damaged = FormatException('Damaged app lock');
    final Object? parsed = jsonDecode(source);
    if (parsed is! Map<String, Object?>) throw damaged;
    if (parsed case {
      'version': 1,
      'salt': final String salt,
      'check': final String check,
      'rounds': final int rounds,
      'code': final bool code,
      'always': final bool always,
      'failures': final int failures,
      'last': final int last,
    } when rounds > 0 && rounds <= costliest && failures >= 0 && last >= 0) {
      final biometrics = parsed['biometrics'];
      if (biometrics is! String?) throw damaged;
      final record = LockRecord(
        salt: base64Decode(salt),
        check: base64Decode(check),
        rounds: rounds,
        code: code,
        always: always,
        biometricCheck: biometrics == null ? null : base64Decode(biometrics),
        attempts: LockAttempts(failures, Duration(milliseconds: last)),
      );
      if (record.salt.length < 16 ||
          record.check.length != 32 ||
          record.biometricCheck != null &&
              record.biometricCheck!.length != 32) {
        throw damaged;
      }
      return record;
    }
    throw damaged;
  }
}

class UnsentWork {
  const UnsentWork({
    this.notes = 0,
    this.pages = 0,
    this.chats = 0,
    this.cards = 0,
    this.places = 0,
  });
  final int notes, pages, chats, cards, places;
  bool get isEmpty => notes + pages + chats + cards + places == 0;

  static UnsentWork count(Map<String, String> stored) {
    var notes = 0, pages = 0, chats = 0, cards = 0, places = 0;
    for (final MapEntry(:key, :value) in stored.entries) {
      final items = _items(value);
      if (key == 'saved.books') {
        places += items
            .where((v) => v is! Map || v['placeUnsent'] == true)
            .length;
      } else if (key == 'saved.recordings') {
        places += items.where((v) => v is! Map || v['unsent'] == true).length;
      } else if (key.startsWith('places.left')) {
        places += items.length;
      } else if (key.startsWith('cards.waiting')) {
        cards += items.length;
      } else if (key.startsWith('notes.waiting') ||
          key.startsWith('notes.drafts') ||
          key.startsWith('notes.words')) {
        notes += items.length;
      } else if (key.startsWith('notebook.unsent')) {
        pages += items.length;
      } else if (key.startsWith('chat.drafts')) {
        chats += _chats(value);
      }
    }
    return UnsentWork(
      notes: notes,
      pages: pages,
      chats: chats,
      cards: cards,
      places: places,
    );
  }

  static int _chats(String value) {
    try {
      if (jsonDecode(value) case final Json drafts) {
        return drafts.values.where((saved) {
          final draft = ChatDraft.fromJson(saved);
          return draft == null || draft.unsent || draft.queue.isNotEmpty;
        }).length;
      }
    } on FormatException {
      return 1;
    }
    return 1;
  }

  static List<Object?> _items(String value) {
    try {
      final parsed = jsonDecode(value);
      return parsed is List ? parsed : [value];
    } on FormatException {
      return [value];
    }
  }
}
